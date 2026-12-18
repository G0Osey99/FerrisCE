// Target-specific size optimizations on eZ80 LLVM bitcode.
#include "llvm/Bitcode/BitcodeWriter.h"
#include "llvm/IR/IRBuilder.h"
#include "llvm/IR/Module.h"
#include "llvm/IR/Verifier.h"
#include "llvm/IRReader/IRReader.h"
#include "llvm/Support/SourceMgr.h"
#include "llvm/Support/raw_ostream.h"

using namespace llvm;

static StringRef singleChunk(Value *Ptr, uint64_t N) {
  auto *G = dyn_cast<GlobalVariable>(Ptr);
  if (!G || !G->isConstant() || !G->hasDefinitiveInitializer())
    return {};
  Constant *Data = G->getInitializer();
  if (auto *S = dyn_cast<ConstantStruct>(Data))
    if (S->getNumOperands() == 1)
      Data = S->getOperand(0);
  auto *Bytes = dyn_cast<ConstantDataArray>(Data);
  if (!Bytes || !Bytes->isString() || Bytes->getNumElements() != N ||
      Bytes->getAsString().contains('\0'))
    return {};
  return Bytes->getAsString();
}

// Before LTO, the SDK print entry still has both arguments. Replace exactly
// one chunk of constant non-NUL bytes with the same TI-OS call as os::flush.
// GlobalDCE can then discard the chunking loop if no dynamic callers remain.
static void printLiterals(Module &M) {
  Function *Print = M.getFunction("__ferrisce_print_str");
  Function *Put = M.getFunction("os_PutStrFull");
  if (!Print || Print->isDeclaration() || !Put || Put->arg_size() != 1 ||
      !Put->getArg(0)->getType()->isPointerTy())
    return;
  for (User *U : make_early_inc_range(Print->users())) {
    auto *Call = dyn_cast<CallInst>(U);
    if (!Call || Call->getCalledFunction() != Print || Call->arg_size() != 2 ||
        !Call->getType()->isVoidTy() || Call->hasOperandBundles())
      continue;
    auto *N = dyn_cast<ConstantInt>(Call->getArgOperand(1));
    if (!N || N->isZero() || N->getValue().ugt(32))
      continue;
    auto *Ptr = Call->getArgOperand(0);
    IRBuilder<> B(Call);
    if (auto *Choice = dyn_cast<SelectInst>(Ptr)) {
      auto Yes = singleChunk(Choice->getTrueValue(), N->getZExtValue());
      auto No = singleChunk(Choice->getFalseValue(), N->getZExtValue());
      if (Yes.empty() || No.empty())
        continue;
      Ptr = B.CreateSelect(Choice->getCondition(), B.CreateGlobalStringPtr(Yes),
                           B.CreateGlobalStringPtr(No));
    } else {
      auto Text = singleChunk(Ptr, N->getZExtValue());
      if (Text.empty())
        continue;
      Ptr = B.CreateGlobalStringPtr(Text);
    }
    B.CreateCall(Put, {Ptr});
    Call->eraseFromParent();
  }
}

// A private 0..N induction variable whose only uses are the test and
// increment can count down from N. The header must gate every backedge:
// in particular, an unrelated branch must never bypass the bound check.
static void narrowCounter(BasicBlock &H) {
  auto *Br = dyn_cast<BranchInst>(H.getTerminator());
  if (!Br || !Br->isConditional())
    return;
  auto *Cmp = dyn_cast<ICmpInst>(Br->getCondition());
  if (!Cmp || !Cmp->hasOneUse() || Cmp->getPredicate() != ICmpInst::ICMP_ULT)
    return;
  auto *I = dyn_cast<PHINode>(Cmp->getOperand(0));
  auto *Bound = dyn_cast<ConstantInt>(Cmp->getOperand(1));
  if (!I || I->getParent() != &H || I->getNumIncomingValues() != 2 ||
      !I->hasNUses(2) || !Bound || Bound->getBitWidth() <= 8 ||
      Bound->getValue().ugt(255))
    return;
  BasicBlock *Body = Br->getSuccessor(0);
  if (Body == &H || Body->getSinglePredecessor() != &H ||
      Body->getSingleSuccessor() != &H)
    return;
  int Back = I->getBasicBlockIndex(Body);
  if (Back < 0 || !isa<ConstantInt>(I->getIncomingValue(1 - Back)) ||
      !cast<ConstantInt>(I->getIncomingValue(1 - Back))->isZero())
    return;
  auto *Add = dyn_cast<BinaryOperator>(I->getIncomingValue(Back));
  if (!Add || !Add->hasOneUse() || Add->getOpcode() != Instruction::Add ||
      Add->getOperand(0) != I || !isa<ConstantInt>(Add->getOperand(1)) ||
      !cast<ConstantInt>(Add->getOperand(1))->isOne())
    return;
  IRBuilder<> B(I);
  auto *Left = B.CreatePHI(B.getInt8Ty(), 2, "remaining");
  Left->addIncoming(B.getInt8(Bound->getZExtValue()), I->getIncomingBlock(1 - Back));
  B.SetInsertPoint(Body->getTerminator());
  Left->addIncoming(B.CreateSub(Left, B.getInt8(1)), Body);
  B.SetInsertPoint(Br);
  Br->setCondition(B.CreateICmpNE(Left, B.getInt8(0)));
  Cmp->eraseFromParent();
  I->dropAllReferences();
  Add->eraseFromParent();
  I->eraseFromParent();
}

// Rust iterators often have a zero-length guard followed by a bottom-tested
// loop. On ADL the duplicated length test can cost a register and a spill
// inside every iteration. Share one header test for simple indexed reductions.
static void shareLengthTest(BasicBlock &Loop) {
  auto *Br = dyn_cast<BranchInst>(Loop.getTerminator());
  if (!Br || !Br->isConditional() || Br->getSuccessor(1) != &Loop ||
      !Loop.hasNPredecessors(2))
    return;
  BasicBlock *Exit = Br->getSuccessor(0);
  if (!Exit->hasNPredecessors(2))
    return;
  auto *Cmp = dyn_cast<ICmpInst>(Br->getCondition());
  if (!Cmp || Cmp->getPredicate() != ICmpInst::ICMP_EQ || !Cmp->hasOneUse() ||
      Cmp->getParent() != &Loop || !Cmp->getOperand(0)->getType()->isIntegerTy(24))
    return;
  auto *Next = dyn_cast<BinaryOperator>(Cmp->getOperand(0));
  if (!Next || Next->getOpcode() != Instruction::Add || Next->getParent() != &Loop ||
      !isa<ConstantInt>(Next->getOperand(1)) || !cast<ConstantInt>(Next->getOperand(1))->isOne())
    return;
  auto *Index = dyn_cast<PHINode>(Next->getOperand(0));
  if (!Index || Index->getParent() != &Loop || Index->getIncomingValueForBlock(&Loop) != Next)
    return;
  BasicBlock *Entry = Index->getIncomingBlock(1 - Index->getBasicBlockIndex(&Loop));
  auto *Guard = dyn_cast<BranchInst>(Entry->getTerminator());
  if (Entry == Exit || !Guard || !Guard->isConditional() || Guard->getSuccessor(0) != Exit ||
      Guard->getSuccessor(1) != &Loop)
    return;
  auto *Empty = dyn_cast<ICmpInst>(Guard->getCondition());
  Value *Len = Cmp->getOperand(1);
  if (!Empty || Empty->getPredicate() != ICmpInst::ICMP_EQ || !Empty->hasOneUse() ||
      Empty->getOperand(0) != Len || !isa<ConstantInt>(Empty->getOperand(1)) ||
      !cast<ConstantInt>(Empty->getOperand(1))->isZero() ||
      Index->getIncomingValueForBlock(Entry) != Empty->getOperand(1))
    return;

  // Only a single accumulator may escape. It must return the initial value
  // on an empty slice and its updated value on the old backedge.
  auto *Result = dyn_cast<PHINode>(&Exit->front());
  if (!Result || isa<PHINode>(Result->getNextNode()))
    return;
  PHINode *Acc = nullptr;
  for (auto &Phi : Loop.phis())
    if (&Phi != Index && Phi.getIncomingValueForBlock(Entry) == Result->getIncomingValueForBlock(Entry) &&
        Phi.getIncomingValueForBlock(&Loop) == Result->getIncomingValueForBlock(&Loop))
      Acc = &Phi;
  if (!Acc)
    return;
  for (Instruction &I : Loop)
    for (User *U : I.users())
      if (U != Result && cast<Instruction>(U)->getParent() != &Loop)
        return;

  Result->replaceAllUsesWith(Acc);
  Result->eraseFromParent();
  BranchInst::Create(&Loop, Guard);
  Guard->eraseFromParent();
  Empty->eraseFromParent();
  BasicBlock *Body = Loop.splitBasicBlock(Loop.getFirstNonPHIIt(), "body");
  BranchInst::Create(&Loop, Br);
  Br->eraseFromParent();
  Cmp->eraseFromParent();
  IRBuilder<> B(Loop.getTerminator());
  B.CreateCondBr(B.CreateICmpEQ(Index, Len), Exit, Body);
  Loop.getTerminator()->eraseFromParent();
}

int main(int argc, char **argv) {
  if (argc != 4)
    return 2;
  LLVMContext C;
  SMDiagnostic Err;
  auto M = parseIRFile(argv[2], Err, C);
  if (!M) {
    Err.print(argv[0], errs());
    return 1;
  }
  if (M->getDataLayout().getPointerSizeInBits() != 24)
    return 2;
  if (StringRef(argv[1]) == "pre")
    printLiterals(*M);
  else if (StringRef(argv[1]) == "post") {
    for (Function &F : *M)
      for (BasicBlock &BB : F)
        narrowCounter(BB);
    for (Function &F : *M)
      for (BasicBlock &BB : F)
        shareLengthTest(BB);
  } else
    return 2;
  if (verifyModule(*M, &errs()))
    return 1;
  std::error_code EC;
  raw_fd_ostream Out(argv[3], EC);
  if (EC) {
    errs() << EC.message() << "\n";
    return 1;
  }
  WriteBitcodeToFile(*M, Out);
  Out.close();
  return Out.has_error();
}

// Target-specific size optimizations on eZ80 LLVM bitcode.
#include "llvm/Bitcode/BitcodeWriter.h"
#include "llvm/IR/Dominators.h"
#include "llvm/IR/IRBuilder.h"
#include "llvm/IR/IntrinsicInst.h"
#include "llvm/IR/Module.h"
#include "llvm/IR/PatternMatch.h"
#include "llvm/IR/Verifier.h"
#include "llvm/IRReader/IRReader.h"
#include "llvm/Support/SourceMgr.h"
#include "llvm/Support/raw_ostream.h"

using namespace llvm;
using namespace llvm::PatternMatch;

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

// Before LTO, the SDK print entry still has both arguments. Replace a
// constant run of up to 32 non-NUL bytes with one os_PutStrFull call on a
// NUL-terminated copy; the linker drops the byte loop if nothing else uses it.
static void printLiterals(Module &M) {
  // The entry is compiler/rt/print.s, so it is only declared here.
  Function *Print = M.getFunction("__ferrisce_print_str");
  if (!Print || Print->use_empty())
    return;
  LLVMContext &C = M.getContext();
  FunctionCallee PutFn = M.getOrInsertFunction(
      "os_PutStrFull", FunctionType::get(IntegerType::get(C, 24),
                                         {PointerType::get(C, 0)}, false));
  auto *Put = dyn_cast<Function>(PutFn.getCallee());
  if (!Put || Put->arg_size() != 1 ||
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

// The same for a rotated (bottom-tested) single-block loop, the form loops
// take now that they are rotated (see hideMinSize):
//   %i = phi [0, %pre], [%next, %loop]   %next = add %i, 1
//   br (icmp ult %i, C | icmp ult %next, C+1 | icmp ne %next, C+1), %loop, %exit
// runs C+1 times. Count an i8 down from C instead and test it against zero.
static void narrowRotatedCounter(BasicBlock &L) {
  auto *Br = dyn_cast<BranchInst>(L.getTerminator());
  if (!Br || !Br->isConditional() || Br->getSuccessor(0) != &L ||
      Br->getSuccessor(1) == &L)
    return;
  auto *Cmp = dyn_cast<ICmpInst>(Br->getCondition());
  if (!Cmp || !Cmp->hasOneUse() || Cmp->getParent() != &L)
    return;
  auto *Bound = dyn_cast<ConstantInt>(Cmp->getOperand(1));
  if (!Bound || Bound->getBitWidth() <= 8)
    return;
  for (PHINode &I : L.phis()) {
    if (I.getNumIncomingValues() != 2 || I.getBasicBlockIndex(&L) < 0)
      continue;
    BasicBlock *Pre = I.getIncomingBlock(1 - I.getBasicBlockIndex(&L));
    auto *Start = dyn_cast<ConstantInt>(I.getIncomingValueForBlock(Pre));
    auto *Next = dyn_cast<BinaryOperator>(I.getIncomingValueForBlock(&L));
    if (!Start || !Start->isZero() || !Next || Next->getOpcode() != Instruction::Add ||
        Next->getOperand(0) != &I || !isa<ConstantInt>(Next->getOperand(1)) ||
        !cast<ConstantInt>(Next->getOperand(1))->isOne())
      continue;
    // Iterations minus one, from the form of the exit test.
    uint64_t B = Bound->getZExtValue(), Last;
    if (Cmp->getOperand(0) == &I && Cmp->getPredicate() == ICmpInst::ICMP_ULT)
      Last = B;
    else if (Cmp->getOperand(0) == Next && B >= 1 &&
             (Cmp->getPredicate() == ICmpInst::ICMP_ULT ||
              Cmp->getPredicate() == ICmpInst::ICMP_NE))
      Last = B - 1;
    else
      continue;
    if (Last == 0 || Last > 255)
      continue;
    // The counter may only feed the test and its own increment.
    bool Private = true;
    for (User *U : I.users())
      Private &= U == Next || U == Cmp;
    for (User *U : Next->users())
      Private &= U == &I || U == Cmp;
    if (!Private)
      continue;
    IRBuilder<> B8(&I);
    auto *Left = B8.CreatePHI(B8.getInt8Ty(), 2, "remaining");
    Left->addIncoming(B8.getInt8(Last), Pre);
    B8.SetInsertPoint(Cmp);
    Left->addIncoming(B8.CreateSub(Left, B8.getInt8(1)), &L);
    Br->setCondition(B8.CreateICmpNE(Left, B8.getInt8(0)));
    Cmp->eraseFromParent();
    I.replaceAllUsesWith(PoisonValue::get(I.getType()));
    Next->eraseFromParent();
    I.eraseFromParent();
    return;
  }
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

// opt-level "z" marks every function minsize, which stops LoopRotate from
// turning while loops into do-while form at any header size. Unrotated loops
// pay a second jump per iteration and hide fill and copy loops from
// LoopIdiomRecognize. Hide minsize from opt (optsize stays) and restore it for
// code generation. Set FERRISCE_KEEP_MINSIZE=1 to leave it alone.
// rustc's ez80 target names the "generic" CPU, which has none of the eZ80
// instructions (LEA, PEA, 24-bit (ix+d) loads, MLT, index half registers).
// CEdev compiles C for "ez80". Use it for every function.
static void useEZ80(Module &M) {
  for (Function &F : M)
    if (!F.isDeclaration())
      F.addFnAttr("target-cpu", "ez80");
}

// TI-OS routines that CEdev declares __tiflags__ expect IY to hold the OS
// flags pointer. Calls from Rust use the C convention, where IY is a scratch
// register, so give them the TI-flags convention: the call then loads IY.
static void useTIFlags(Module &M) {
  static const char *const Names[] = {
      "boot_GetBatteryStatus", "os_ArcChk",       "os_ClrLCD",
      "os_ClrLCDFull",         "os_ClrTxtShd",    "os_DelRes",
      "os_DisableAPD",         "os_DrawStatusBar", "os_EnableAPD",
      "os_HomeUp",             "os_Int24ToReal",  "os_MoveDown",
      "os_MoveUp",             "os_NewLine",      "os_RunIndicOff",
      "os_RunIndicOn"};
  for (const char *Name : Names) {
    Function *F = M.getFunction(Name);
    if (!F || !F->isDeclaration())
      continue;
    F->setCallingConv(CallingConv::Z80_TIFlags);
    for (User *U : F->users())
      if (auto *Call = dyn_cast<CallBase>(U))
        if (Call->getCalledOperand() == F)
          Call->setCallingConv(CallingConv::Z80_TIFlags);
  }
}

static void hideMinSize(Module &M) {
  if (getenv("FERRISCE_KEEP_MINSIZE"))
    return;
  for (Function &F : M)
    if (F.hasFnAttribute(Attribute::MinSize)) {
      F.removeFnAttr(Attribute::MinSize);
      F.addFnAttr("ferrisce-minsize");
    }
}

static void restoreMinSize(Module &M) {
  for (Function &F : M)
    if (F.hasFnAttribute("ferrisce-minsize")) {
      F.removeFnAttr("ferrisce-minsize");
      F.addFnAttr(Attribute::MinSize);
    }
}

// Bounds checks on indices that count down. A shell or insertion sort reads
// a[j - gap] with j starting at an index that was already used, and stepping
// down by gap only while j >= gap. LLVM cannot relate j to its start, so it
// keeps the check. Prove "X < N" for a trapping `icmp ult X, N` from:
//  - an earlier load or store at index X of a global array of at most N
//    elements (out of bounds would already be undefined behaviour),
//  - an earlier branch that only continues when X < N,
//  - X = P - S where every edge into P's block requires P >= S, so X <= P,
//  - X a loop phi whose values are proven or are such a subtraction of X.
namespace {
struct DownCount {
  DominatorTree &DT;
  SmallPtrSet<Value *, 8> Visiting;

  // Every edge into Phi's block carries a value V known to be >= S.
  bool atLeast(PHINode *Phi, Value *S) {
    for (unsigned I = 0; I != Phi->getNumIncomingValues(); ++I) {
      auto *Br = dyn_cast<BranchInst>(Phi->getIncomingBlock(I)->getTerminator());
      Value *V = Phi->getIncomingValue(I);
      ICmpInst::Predicate Pred;
      Value *A, *B;
      if (!Br || !Br->isConditional() ||
          !match(Br->getCondition(), m_ICmp(Pred, m_Value(A), m_Value(B))) || A != V ||
          B != S)
        return false;
      bool Taken = Br->getSuccessor(0) == Phi->getParent();
      if (Br->getSuccessor(0) == Br->getSuccessor(1) ||
          !(Pred == ICmpInst::ICMP_ULT && !Taken) && !(Pred == ICmpInst::ICMP_UGE && Taken))
        return false;
    }
    return true;
  }

  static uint64_t elements(GetElementPtrInst *G, Value *X) {
    auto *Base = dyn_cast<GlobalVariable>(G->getPointerOperand());
    if (!Base || !G->isInBounds() || !Base->hasDefinitiveInitializer() ||
        G->getOperand(G->getNumOperands() - 1) != X)
      return 0;
    const DataLayout &DL = G->getModule()->getDataLayout();
    uint64_t Size = DL.getTypeAllocSize(Base->getValueType());
    uint64_t Elem = DL.getTypeAllocSize(G->getResultElementType());
    if (G->getNumIndices() == 2) {
      auto *Zero = dyn_cast<ConstantInt>(G->getOperand(1));
      if (!Zero || !Zero->isZero())
        return 0;
    } else if (G->getNumIndices() != 1)
      return 0;
    return Elem ? Size / Elem : 0;
  }

  bool accessed(Value *X, uint64_t N, Instruction *At) {
    for (User *U : X->users()) {
      auto *G = dyn_cast<GetElementPtrInst>(U);
      uint64_t Count = G ? elements(G, X) : 0;
      if (!Count || Count > N)
        continue;
      for (User *M : G->users()) {
        auto *I = dyn_cast<Instruction>(M);
        bool Access = (isa<LoadInst>(I) && cast<LoadInst>(I)->getPointerOperand() == G) ||
                      (isa<StoreInst>(I) && cast<StoreInst>(I)->getPointerOperand() == G);
        if (Access && !cast<Instruction>(I)->isVolatile() && I != At && DT.dominates(I, At))
          return true;
      }
    }
    return false;
  }

  bool guarded(Value *X, Value *N, Instruction *At) {
    for (auto *Node = DT.getNode(At->getParent()); Node; Node = Node->getIDom()) {
      BasicBlock *D = Node->getBlock();
      BasicBlock *Pred = D->getSinglePredecessor();
      auto *Br = Pred ? dyn_cast<BranchInst>(Pred->getTerminator()) : nullptr;
      ICmpInst::Predicate P;
      Value *A, *B;
      if (!Br || !Br->isConditional() || Br->getSuccessor(0) == Br->getSuccessor(1) ||
          !match(Br->getCondition(), m_ICmp(P, m_Value(A), m_Value(B))) || A != X || B != N)
        continue;
      if ((P == ICmpInst::ICMP_ULT && Br->getSuccessor(0) == D) ||
          (P == ICmpInst::ICMP_UGE && Br->getSuccessor(1) == D))
        return true;
    }
    return false;
  }

  // X <= P without wrapping, where X = P - S.
  PHINode *stepDown(Value *X) {
    Value *P, *S;
    if (!match(X, m_Sub(m_Value(P), m_Value(S))))
      return nullptr;
    auto *Phi = dyn_cast<PHINode>(P);
    // S must be the same value on every iteration: defined before the loop.
    auto *SI = dyn_cast<Instruction>(S);
    if (!Phi || (SI && !DT.properlyDominates(SI->getParent(), Phi->getParent())))
      return nullptr;
    return atLeast(Phi, S) ? Phi : nullptr;
  }

  bool less(Value *X, Value *N, Instruction *At) {
    auto *C = dyn_cast<ConstantInt>(N);
    if ((C && accessed(X, C->getZExtValue(), At)) || guarded(X, N, At))
      return true;
    if (!Visiting.insert(X).second)
      return false;
    bool Ok = false;
    if (PHINode *P = stepDown(X))
      Ok = less(P, N, At);
    else if (auto *Phi = dyn_cast<PHINode>(X)) {
      Ok = true;
      for (unsigned I = 0; I != Phi->getNumIncomingValues(); ++I) {
        Value *V = Phi->getIncomingValue(I);
        if (stepDown(V) != Phi && !less(V, N, Phi->getIncomingBlock(I)->getTerminator()))
          Ok = false;
      }
    }
    Visiting.erase(X);
    return Ok;
  }
};
} // namespace

static bool isTrap(BasicBlock *BB) {
  auto *Call = dyn_cast<IntrinsicInst>(&BB->front());
  return Call && Call->getIntrinsicID() == Intrinsic::trap &&
         isa<UnreachableInst>(Call->getNextNode());
}

static void dropDownCountChecks(Function &F) {
  if (F.isDeclaration())
    return;
  DominatorTree DT(F);
  SmallVector<BranchInst *, 4> Proven;
  for (BasicBlock &BB : F) {
    auto *Br = dyn_cast<BranchInst>(BB.getTerminator());
    ICmpInst::Predicate P;
    Value *X, *N;
    if (!Br || !Br->isConditional() || !isTrap(Br->getSuccessor(1)) ||
        !match(Br->getCondition(), m_ICmp(P, m_Value(X), m_Value(N))) ||
        P != ICmpInst::ICMP_ULT)
      continue;
    DownCount D{DT, {}};
    if (D.less(X, N, cast<Instruction>(Br->getCondition())))
      Proven.push_back(Br);
  }
  for (BranchInst *Br : Proven) {
    BasicBlock *Trap = Br->getSuccessor(1);
    BranchInst::Create(Br->getSuccessor(0), Br);
    Value *Cond = Br->getCondition();
    Br->eraseFromParent();
    if (auto *I = dyn_cast<Instruction>(Cond); I && I->use_empty())
      I->eraseFromParent();
    if (pred_empty(Trap))
      Trap->eraseFromParent();
  }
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
  if (StringRef(argv[1]) == "pre") {
    printLiterals(*M);
    useEZ80(*M);
    useTIFlags(*M);
    hideMinSize(*M);
  } else if (StringRef(argv[1]) == "post") {
    restoreMinSize(*M);
    for (Function &F : *M)
      dropDownCountChecks(F);
    for (Function &F : *M)
      for (BasicBlock &BB : F) {
        narrowCounter(BB);
        narrowRotatedCounter(BB);
      }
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

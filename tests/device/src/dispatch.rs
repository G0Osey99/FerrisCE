//! Dynamic dispatch, closures, function pointer tables, recursion and
//! statics.
use core::cell::Cell;
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![trait_objects, closures, fn_tables, recursion, statics, enums];
pub const VALUES: &[Value] = ferrisce::values![dispatch_digest];

trait Shape {
    fn area(&self) -> u32;
    fn name(&self) -> &'static str;
    fn scale(&mut self, k: u8);
}

struct Rect(u16, u16);
struct Square(u16);

impl Shape for Rect {
    fn area(&self) -> u32 { self.0 as u32 * self.1 as u32 }
    fn name(&self) -> &'static str { "rect" }
    fn scale(&mut self, k: u8) { self.0 *= k as u16; self.1 *= k as u16; }
}
impl Shape for Square {
    fn area(&self) -> u32 { self.0 as u32 * self.0 as u32 }
    fn name(&self) -> &'static str { "square" }
    fn scale(&mut self, k: u8) { self.0 *= k as u16; }
}

#[inline(never)]
fn total(shapes: &[&dyn Shape]) -> u32 {
    shapes.iter().map(|s| s.area()).sum()
}

fn trait_objects() -> Result<(), u32> {
    let mut r = Rect(bb(3), bb(400));
    let mut s = Square(bb(300));
    check!(total(&[&r, &s]) == 1200 + 90000);
    let list: [&mut dyn Shape; 2] = [&mut r, &mut s];
    for shape in list {
        shape.scale(bb(2));
    }
    check!(r.area() == 4800 && s.area() == 360000);
    let named: &dyn Shape = bb(&s);
    check!(named.name() == "square");
    Ok(())
}

fn apply<F: Fn(u32) -> u32>(f: F, x: u32) -> u32 { f(f(x)) }
#[inline(never)]
fn apply_dyn(f: &dyn Fn(u32) -> u32, x: u32) -> u32 { f(x) }
#[inline(never)]
fn make_adder(k: u32) -> impl Fn(u32) -> u32 { move |x| x + k }

fn closures() -> Result<(), u32> {
    let k = bb(1000u32);
    check!(apply(|x| x * 3 + k, bb(2)) == 4018);
    check!(apply_dyn(&|x| x ^ k, bb(7)) == 7 ^ 1000);
    let add = make_adder(bb(70000));
    check!(add(bb(5)) == 70005);
    let mut count = 0u8;
    let mut bump = || count += 1;
    bump();
    bump();
    check!(count == 2);
    let cell = Cell::new(5u16);
    let set = |v| cell.set(cell.get() * v);
    set(bb(3));
    check!(cell.get() == 15);
    Ok(())
}

fn double(x: u16) -> u16 { x * 2 }
fn square(x: u16) -> u16 { x * x }
fn negate(x: u16) -> u16 { x.wrapping_neg() }
static OPS: [(&str, fn(u16) -> u16); 3] = [("double", double), ("square", square), ("negate", negate)];

fn fn_tables() -> Result<(), u32> {
    let mut x = bb(3u16);
    for (_, op) in OPS.iter() {
        x = op(x);
    }
    check!(x == (36u16).wrapping_neg());
    let pick = OPS[bb(1usize)].1;
    check!(pick(bb(12)) == 144 && OPS[2].0 == "negate");
    Ok(())
}

#[inline(never)]
fn fib(n: u8) -> u32 { if n < 2 { n as u32 } else { fib(n - 1) + fib(n - 2) } }
#[inline(never)]
fn ackermann(m: u16, n: u16) -> u16 {
    match (m, n) {
        (0, n) => n + 1,
        (m, 0) => ackermann(m - 1, 1),
        (m, n) => ackermann(m - 1, ackermann(m, n - 1)),
    }
}

fn recursion() -> Result<(), u32> {
    check!(fib(bb(18)) == 2584);
    check!(ackermann(bb(2), bb(3)) == 9);
    Ok(())
}

static mut COUNTER: u32 = 0;
static TABLE: [u32; 4] = [1, 10, 100, 1000];
static GREETING: &str = "static string";

fn statics() -> Result<(), u32> {
    unsafe {
        let p = core::ptr::addr_of_mut!(COUNTER);
        *p += bb(5);
        *p *= 3;
        check!(*p == 15);
        *p = 0;
    }
    check!(TABLE.iter().sum::<u32>() == 1111 && GREETING.len() == 13);
    let addr = TABLE.as_ptr() as usize;
    #[cfg(target_arch = "ez80")]
    check!(addr >= 0xD0_0000 && addr < 0xD6_5800 || addr < 0x40_0000);
    let _ = addr;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op { Nop, Push(u16), Add, Mul, Dup, Swap, Jz(u8), Halt }

#[inline(never)]
fn exec(code: &[Op]) -> Option<u16> {
    let (mut stack, mut sp, mut pc) = ([0u16; 8], 0usize, 0usize);
    for _ in 0..200 {
        match *code.get(pc)? {
            Op::Nop => {}
            Op::Push(v) => { *stack.get_mut(sp)? = v; sp += 1; }
            Op::Add => { sp -= 1; stack[sp - 1] = stack[sp - 1].wrapping_add(stack[sp]); }
            Op::Mul => { sp -= 1; stack[sp - 1] = stack[sp - 1].wrapping_mul(stack[sp]); }
            Op::Dup => { stack[sp] = stack[sp - 1]; sp += 1; }
            Op::Swap => stack.swap(sp - 1, sp - 2),
            Op::Jz(t) => { sp -= 1; if stack[sp] == 0 { pc = t as usize; continue; } }
            Op::Halt => return stack.get(sp.checked_sub(1)?).copied(),
        }
        pc += 1;
    }
    None
}

fn enums() -> Result<(), u32> {
    use Op::*;
    let prog = bb([Push(6), Dup, Mul, Push(1), Swap, Nop, Add, Push(0), Jz(10), Push(99), Halt]);
    check!(exec(&prog) == Some(37));
    check!(exec(bb(&[Push(1), Push(2)])).is_none());
    #[cfg(target_arch = "ez80")]
    // u16 is 2-byte aligned to match CEdev's C struct layout.
    check!(core::mem::size_of::<Op>() == 4 && core::mem::size_of::<Option<Op>>() == 4);
    Ok(())
}

fn dispatch_digest() -> u64 {
    let shapes: [&dyn Shape; 3] = [&Rect(3, 7), &Square(11), &Rect(200, 300)];
    let mut h = total(bb(&shapes)) as u64;
    for i in 0..20 {
        h = h.wrapping_mul(31) + apply_dyn(&|x| x.rotate_left(i) ^ 0x5a5a, bb(i)) as u64;
        h ^= fib(bb(i as u8)) as u64;
    }
    h
}

"""Lower the scalar subset of optimized Rust 1.83 IR to CEdev LLVM 19."""
import sys
import json
import re
from pathlib import Path

IMPORTS = {
    "ce_index": ("i16", ["i16"]),
    "ce_store": ("i8", ["i16", "i8"]),
    "ce_sum": ("i32", ["i16", "i16"]),
    "ce_rect": ("void", ["i16"] * 5),
    "ce_mask": ("void", ["i16", "i16", "i16", "i8", "i16"]),
    "ce_sample": ("i32", ["i16", "i16"]),
    "ce_keys": ("i8", ["i8"]),
    "ce_fill": ("i8", ["i16", "i16", "i8"]),
    "ce_move": ("i8", ["i16"] * 3),
    "ce_clear": ("void", []),
    "ce_put": ("void", ["i8"]),
    "ce_key": ("i8", []),
    "ce_base": ("i32", []),
    "ce_read": ("i16", ["i32"]),
    "ce_write": ("i8", ["i32", "i8"]),
}

def lower(rust, ce):
    header = [line for line in ce.splitlines() if line.startswith("target ")]
    if 'target triple = "ez80"' not in header or "p:24:8" not in header[0]:
        raise ValueError("Expected the CEdev 24-bit layout")
    functions = re.findall(r"^define .*?^}", rust, re.M | re.S)
    declarations = re.findall(r"^declare .*", rust, re.M)
    output = []
    entry = False
    for body in functions + declarations:
        if re.search(r"\b(ptr|load|store|alloca|getelementptr|asm|invoke|fastcc|float|double|(?<![.%])i(?!1\b|8\b|16\b|32\b)\d+)\b|[!<>]", body):
            raise ValueError("Unsupported host IR in " + body.splitlines()[0])
        body = re.sub(r"\b(?:zeroext|signext|noundef) |range\([^)]*\) ", "", body)
        sig = re.match(r"(define|declare) (void|i8|i16|i32) @(\w+)\(([^)]*)\)", body)
        if not sig:
            raise ValueError("Unsupported ABI: " + body.splitlines()[0])
        kind, result, name, args = sig.groups()
        types = [a.split()[0] for a in args.split(",") if a]
        if any(t not in ("i8", "i16", "i32") for t in types):
            raise ValueError("Unsupported arguments: " + args)
        if kind == "declare":
            if IMPORTS.get(name) != (result, types):
                raise ValueError("Unsupported external: " + name)
        elif name == "ce_main":
            entry = (result, types) == ("i8", [])
        elif name == "ce_wait" and (result, types) == ("void", []):
            pass
        elif name.startswith("ce_"):
            raise ValueError("Reserved runtime name: " + name)
        body = re.sub(r" #\d+", "", body)
        body = body.replace(" {\n", " minsize optsize noinline nounwind {\n")
        output.append(body)
    if not entry:
        raise ValueError('Export #[no_mangle] pub extern "C" fn ce_main() -> u8')
    return "\n".join(header + output) + "\n"

if __name__ == "__main__":
    # Cargo 1.83 emits IR beside the hashed metadata file.
    metadata, = (Path(f) for line in Path("build/artifacts.jsonl").read_text().splitlines()
                 for item in [json.loads(line)] if item.get("manifest_path") == str(Path.cwd() / "Cargo.toml")
                 for f in item["filenames"] if f.endswith(".rmeta"))
    rust = metadata.with_name(metadata.stem.removeprefix("lib") + ".ll").read_text()
    Path("build/kernel.ll").write_text(rust)
    Path("build/rust.ll").write_text(lower(rust, Path("build/reference.ll").read_text()))
    if "reference" in sys.argv[1:]:
        # Same call sites and runtime. Replace only the measured kernels.
        ref = Path("build/rust.ll").read_text()
        c = Path("build/reference.ll").read_text()
        for symbol in ("crc_step", "mix16", "mix32"):
            pattern = rf"^define [^\n]*@{symbol}\(.*?^}}"
            function, = re.findall(pattern, c, re.M | re.S)
            function = re.sub(r", !llvm.loop !\d+", "", function)
            function = re.sub(r"#\d+ \{", "minsize optsize noinline nounwind {", function)
            ref, count = re.subn(pattern, function, ref, flags=re.M | re.S)
            if count != 1:
                raise ValueError(f"Expected one {symbol} function")
        Path("build/reference.ll").write_text(ref)

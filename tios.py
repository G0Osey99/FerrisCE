"""Run the existing TI84-Custom CEmu fork with a private disposable ROM."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

breaks, mode, name, project = sys.argv[1:5]
unit = sys.argv[5] if len(sys.argv) > 5 else "rust"
orbit = Path.cwd() == Path(__file__).resolve().parent / "examples/orbit" and mode == "test"
controls = (
    "press right; wait 150; shot right.png; press up; wait 150; shot chord.png; "
    "wait 250; shot held.png; release right; wait 150; shot up.png; "
    "release up; wait 150; shot neutral.png; "
) if orbit else ""
if unit == "flight" and mode == "test":
    controls = "wait 450; shot motion.png; wait 450; shot later.png; "
capture = unit == "flight" and os.environ.get("FERRISCE_CAPTURE") == "1"
if capture:
    controls += "".join(f"shot frame{i:03}.png; wait 50; " for i in range(200))
script = (
    f"wait 8000; tap clear; send {name}.8xp; "
    f"{breaks}runasm {name} 2; wait 1500; shot screen.png; "
    + controls + "tap enter; wait 1000; shot after.png"
)
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp) / "work.rom"
    shutil.copyfile(os.environ["FERRISCE_ROM"], work)
    # Keep the post-exit program list private. The runner splits paths on spaces.
    after = Path(tmp) / "after.png"
    shutil.copyfile(f"build/{unit}/bin/{name}.8xp", Path(tmp) / f"{name}.8xp")
    subprocess.run([os.environ["FERRISCE_CEMU"], "-q", "--rom", work, "-e", script],
                   cwd=tmp, check=True, timeout=90)
    shutil.copyfile(Path(tmp) / "screen.png", "build/screen.png")
    if capture:
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-framerate", "20",
                        "-i", str(Path(tmp)/"frame%03d.png"), "-vf", "scale=960:720:flags=neighbor",
                        "-c:v", "libx264", "-crf", "13", "-pix_fmt", "yuv420p", "-movflags",
                        "+faststart", "build/flight/flight.mp4"], check=True)
    if mode == "test":
        from PIL import Image
        # Ignore clock, battery and other variable status indicators.
        def text_line(path):
            with Image.open(path) as image:
                return image.convert("RGB").crop((0, 50, 320, 82)).tobytes()
        if project == "demo" and text_line("build/screen.png") != text_line("tests/tios-pass.png"):
            sys.exit("TI-OS did not display the verified PASS line")
        if unit == "flight":
            frames = []
            for f in ("screen", "motion", "later"):
                with Image.open(Path(tmp) / (f + ".png")) as im:
                    rgb = im.convert("RGB")
                    if rgb.size != (320,240):
                        sys.exit("Unexpected display dimensions")
                    frames.append(rgb)
                shutil.copyfile(Path(tmp)/(f+".png"),Path("build/flight")/(f+".png"))
            titles = {im.crop((10,12,160,60)).tobytes() for im in frames}
            # The static lettering stays in place while the plane travels.
            if len(titles)!=1 or len(frames[0].crop((16,17,160,38)).getcolors()) < 2:
                sys.exit("Flight title was missing or unstable")
            centers = []
            for im in frames:
                plane = [(x,y) for x in range(320) for y in range(85,116)
                         if min(im.getpixel((x,y))) > 210]
                if len(plane)<40:
                    sys.exit("Missing aircraft")
                centers.append(sum(x for x,y in plane)//len(plane))
            if len(set(centers)) != 3:
                sys.exit("Aircraft did not move")
            print("Flight positions:", centers)
        if orbit:
            # Track the white nose of the ship and require the rest of the sky
            # to remain unchanged outside its movement area.
            positions = {"screen": (134,38), "right": (154,38), "chord": (154,17),
                         "held": (154,17), "up": (134,17), "neutral": (134,38)}
            frames = {}
            for frame, (x,y) in positions.items():
                with Image.open(Path(tmp) / (frame + ".png")) as image:
                    rgb = image.convert("RGB")
                    frames[frame] = rgb.tobytes()
                    nose = rgb.crop((106,10,210,128))
                    white = [(i+106,j+10) for j in range(nose.height) for i in range(nose.width)
                             if nose.getpixel((i,j)) == (255,255,255)]
                    if not white or white[0] != (x+18,y):
                        sys.exit(f"Unexpected ship position in {frame}: {white[:1]}")
                    if frame == "chord":
                        shutil.copyfile(Path(tmp) / "chord.png", "build/chord.png")
            if frames["held"] != frames["chord"] or frames["neutral"] != frames["screen"]:
                sys.exit("Held or released keys produced inconsistent frames")
            print("ORBIT: right, up+right, sustained chord, up and neutral verified")
        with Image.open(after) as image:
            header = image.convert("RGB").crop((12, 37, 302, 55))
            if hashlib.sha256(header.tobytes()).hexdigest() != "9e14c38179291e5ffe2fdb65c3b7939956d4f452e3996264d409f7ceb9903951":
                sys.exit("Expected the launcher after Enter")

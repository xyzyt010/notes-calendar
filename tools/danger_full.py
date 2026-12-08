import sys
from PIL import Image

im = Image.open(sys.argv[1]).convert("RGB")
D = (242, 184, 181)
hits = [y for y in range(0, im.size[1]) if any(
    all(abs(a - b) <= 30 for a, b in zip(im.getpixel((x, y)), D)) for x in range(300, 1300))]
print("danger rows:", (min(hits), max(hits)) if hits else "none")
n = sum(1 for y in range(0, im.size[1]) for x in range(0, im.size[0])
        if all(abs(a - b) <= 30 for a, b in zip(im.getpixel((x, y)), D)))
print("danger px total:", n)
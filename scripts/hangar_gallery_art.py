"""Add safety fascias and wayfinding to the existing upper hangar galleries.

blender -b --factory-startup --python scripts/hangar_gallery_art.py
The shuttlebay's original structural floor, stair access and guardrails stay in
place. These overlays identify the pedestrian-only level without putting any
new geometry on the active flight deck.
"""
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from construction_art import ASSETS, MATS, box, create, export, material, setup

FONT = {
    "C": ["01110","10001","10000","10000","10000","10001","01110"],
    "R": ["11110","10001","10001","11110","10100","10010","10001"],
    "E": ["11111","10000","10000","11110","10000","10000","11111"],
    "W": ["10001","10001","10001","10101","10101","11011","10001"],
    "A": ["01110","10001","10001","11111","10001","10001","10001"],
    "L": ["10000","10000","10000","10000","10000","10000","11111"],
    "K": ["10001","10010","10100","11000","10100","10010","10001"],
    " ": ["00000"] * 7,
}


def sign(side, z):
    # Inward face of the sign; reverse the text along Z on the opposite side.
    box("Crew-only gallery sign housing", (side*15.65,4.25,z),
        (.18,.59,3.36), "gallery_sign", .018)
    pixels, faces = [], []
    text, step = "CREW WALK", .055
    width = (len(text)*6-1)*step
    x = side*15.553
    for column, letter in enumerate(text):
        for row, dots in enumerate(FONT[letter]):
            for col, dot in enumerate(dots):
                if dot == "0":
                    continue
                a = (column*6+col)*step - width/2
                y = 4.25 + (3.5-row)*step
                z0 = z-side*a
                z1 = z-side*(a+step*.86)
                start = len(pixels)
                pixels.extend([(x,y,z0),(x,y,z1),(x,y-step*.86,z1),(x,y-step*.86,z0)])
                faces.append(tuple(range(start,start+4)))
    create("Crew walkway lettering", pixels, faces, "gallery_letter", 0)


def main():
    setup()
    MATS["gallery_sign"] = material("gallery_sign", (.075,.13,.17))
    MATS["gallery_letter"] = material("gallery_letter", (.78,.90,.91), .58)
    MATS["gallery_edge"] = material("gallery_edge", (.56,.46,.26))
    MATS["gallery_line"] = material("gallery_line", (.21,.42,.47))
    for side in [-1,1]:
        # Original walkway top y=3.795, spans abs(x) 15.85..20.75 and z -.5..52.5.
        # This kick plate is below the existing handrail and no higher than a
        # pedestrian's shins; sight lines, stairs and deck access remain open.
        box("Pedestrian gallery kick plate", (side*15.82,3.93,26.),
            (.12,.36,52.8), "graphite", .014)
        box("Amber gallery boundary", (side*15.74,4.09,26.),
            (.08,.075,52.8), "gallery_edge", .01)
        # A continuous, distinct cool inset line along the upper walking deck.
        box("Pedestrian-only floor line", (side*16.55,3.807,26.),
            (.23,.018,51.4), "gallery_line", 0)
        for z in [7.,20.5,34.5,47.5]:
            sign(side,z)
    export(ASSETS / "pedestrian_gallery.mesh")


if __name__ == "__main__":
    main()

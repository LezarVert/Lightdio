#!/usr/bin/env python3
"""Génère le petit corpus WAV utilisé pour les tests de lecture.

Les fichiers sont placés dans `<dir>/music/a00000/01.wav`, etc. C'est
l'arborescence attendue par le jeu de test `lightdio-perf` (10 000 albums en
base, mais seuls quelques albums ont de vrais fichiers audio).
"""

import argparse
import math
import os
import struct
import wave


def write_wav(path: str, seconds: int, rate: int, tone: int | None) -> None:
    frames = rate * seconds
    if tone is None:
        samples = b"\x00\x00" * frames
    else:
        samples = b"".join(
            struct.pack("<h", int(300 * math.sin(2 * math.pi * tone * n / rate)))
            for n in range(frames)
        )

    os.makedirs(os.path.dirname(path), exist_ok=True)
    with wave.open(path, "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(rate)
        file.writeframes(samples)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dir", default="/tmp/lightdio-perf", help="racine du corpus")
    parser.add_argument("--albums", type=int, default=8, help="nombre d'albums (a00000…)")
    parser.add_argument("--tracks", type=int, default=2, help="pistes par album")
    parser.add_argument("--seconds", type=int, default=155, help="durée de chaque piste")
    parser.add_argument("--rate", type=int, default=8000, help="fréquence d'échantillonnage")
    parser.add_argument("--tone", type=int, default=None, help="fréquence du sinus (défaut : silence)")
    args = parser.parse_args()

    for album in range(args.albums):
        for track in range(1, args.tracks + 1):
            path = os.path.join(
                args.dir, "music", f"a{album:05d}", f"{track:02d}.wav"
            )
            write_wav(path, args.seconds, args.rate, args.tone)

    total = args.albums * args.tracks
    print(f"{total} fichiers WAV générés dans {os.path.join(args.dir, 'music')}")


if __name__ == "__main__":
    main()

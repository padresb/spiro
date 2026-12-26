# Spirograph for VioletOS

**Draw patterns with gears.**

Tap the **ⓘ** button at the top right of the main screen for a short guide with examples. Scroll to read more. Tap Back or swipe right from the left edge to return.

<img src="preview.png" width="245" alt="Spirograph in Violet Agent Preview"> <img src="guide.png" width="245" alt="First steps in the Spirograph guide">

[Download v0.2.0](https://github.com/padresb/spiro/releases/tag/v0.2.0) · [VioletOS mission #192](https://github.com/Immortal-Protocols/VioletOS/issues/192)

The two screens above are from the AArch64 build in Violet Agent Preview. All 17 host tests passed. The guide works offline and requires no additional permissions.

## Get started

Turn three dials to draw a closed curve. Add another in a different ink and keep the first one underneath.

<details><summary>Earlier examples from v0.1.0</summary>

<img src="layered.png" width="310" alt="The editor with a violet curve and a coral curve on the same canvas">

</details>

## Try it

- Drag **Ring**, **Wheel** or **Pen** up or down. Tap the left or right half of a dial for a single step.
- Tap **Inside** to roll outside the ring. Tap the line weight and ink to cycle through three widths and six colors, including black.
- **Add layer** keeps the current curve and starts a new one with a different pen position and ink. Turn the dials to change only that top layer. A design can hold eight layers.
- **Undo** reverses one edit at a time, up to 24 edits in this session. One drag counts as one edit.
- **Save** keeps the entire design in the six-slot **Library**. Tap a thumbnail to reopen it. Choose **New pattern** for a fresh canvas. Removing a favorite requires two taps on its thumbnail.
- **Export** writes the complete 640 × 640 drawing as a 24-bit BMP under `/data/spiro/`. Older exports keep their filenames.

The working drawing and favorites are saved together in `/data/spiro/book`. The editor caches completed layers while the active one changes. The ring and wheel tooth counts determine the first complete orbit using their greatest common divisor.

## Build and test

Place this repository at `apps/spiro` in a Violet Agent Rust workspace with the bundled Violet library. From the workspace root run

```sh
cargo test --offline -p spiro
./build spiro
```

The tests cover closure, drawing bounds, dial gestures, layering, undo, saving, and BMP output. The earlier example is a host render of the editor. The AArch64 build passed Violet's ELF validation. Phone performance and haptic feel still need a device check.

Built by [@padresb](https://github.com/padresb) for [Immortal-Protocols/VioletOS#192](https://github.com/Immortal-Protocols/VioletOS/issues/192).

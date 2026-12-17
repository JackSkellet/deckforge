# Generated APNG fixtures

These tiny 4-by-4 RGBA images were generated locally with Pillow. They contain
only solid red, blue, green and transparent pixels; no external artwork.

`infinite.png` and `finite.png` have red/blue frames lasting 40/80 ms with loop
counts zero and two. `poster.png` adds a separate green default image, followed
by the same red/blue animation played once. `single-poster.png` has the green
default image and a single red animation frame lasting 40 ms, played once.

`disposal.png` has three frames lasting 40/80/120 ms. Start with opaque red,
change the top-left pixel to blue, then use a transparent frame with a green
bottom-right pixel. Pillow save options are `disposal=[0,1,0]`,
`blend=[0,0,1]`, `loop=1`, `save_all=True`. The final top-left pixel is transparent
after background disposal. Pillow's decoded frames were checked independently
when generating the fixture.

WebP composition tests reuse the generated chunk fixture in
`src/background_movie.rs`, which includes partial frames, alpha blending,
background disposal and finite/infinite loops. Process and native tests generate
their own 32-by-32 images in temporary folders.

# Vyvræl brand assets

Copyright (C) 2026 Nexxus Drako Multimedia. **All rights reserved.**

The files in this directory are **not** covered by the GPL-3.0-or-later
licence that covers Vyvræl's code. They are the brand of Nexxus Drako
Multimedia and of the engine. They depict Lilith, the engine's face, and in
the studio's logo Nexxus Drako, the VTuber who owns Nexxus Drako Multimedia.
You may not copy, modify, redistribute or use them, in a fork or anywhere
else, without written permission from Nexxus Drako Multimedia. Showing them
unmodified to refer to Vyvræl itself or to Nexxus Drako (for example in a
rating list or an article about the engine) is welcome.

If you fork Vyvræl, remove this directory and give your engine its own name
and artwork.

## How Vyvræl is presented

The brand follows the Nexxus Drako Multimedia
[design system](https://github.com/NexxusDrakoMultimedia/design-system).
What is Vyvræl's own:

- **Name:** Vyvræl, with the æ, wherever it is read by people. Vyvrael only
  where plain letters are needed: file names, commands, web addresses, and
  once on a page so that people can search for it.
- **One line:** "A dragon-flavoured UCI chess engine in Rust, built with AI
  and playing for the attack." Word for word. It states a style goal, not a
  measured strength.
- **Short paragraph:** "Vyvræl is a free, open source chess engine from
  Brisbane, Australia. It has no window or board of its own: you add it to a
  chess app and play or analyse there."
- **Country:** Australia, wherever one is asked for or shown.
- **AI:** 0RWX AI:X (AI made), wherever the engine is presented.
- **Face:** Lilith, from Team Vyktory in the studio's VTuber roster. She
  stands for the engine; Nexxus stays in the studio's own logo.
- **Mark:** Lilith's head and shoulders in full colour on maroon, in a gold
  ring. Don't recolour, stretch or crop it.
- **Wordmark:** VYVRÆL in Orbitron, gold on maroon or on black.
- **Colours:** maroon `#7f0000` and gold `#ffd900`, with black and white,
  flat. The low-poly pattern is a texture and never lies directly under text.

## The files

| File | What it is | Source |
| --- | --- | --- |
| `vyvrael-lilith.webp` | Lilith, the full figure on a transparent ground, 924 by 2000 pixels. The other pictures of her are made from it. | Nexxus Drako Multimedia, a VRoid Studio model in a free outfit from its defaults; licences checked by the maintainer; added 2026-12-23 |
| `vyvrael-avatar.png` | The engine's avatar: the mark on a maroon square, 512 by 512 pixels, for profiles and icons. Before 2026-12-23 this file was a render of Nexxus Drako. | made by `website/make_images.py` |
| `web/avatar-ring.webp`, `web/icon-192.png`, `web/apple-touch-icon.png`, `web/favicon.ico` | The mark in the website's sizes. | made by `website/make_images.py` |
| `web/share-1200x630.png` | The picture shown with a link to the website: the mark, the wordmark and what Vyvræl is. | made by `website/make_images.py` |
| `web/ndm-horizontal-gold.webp` | The studio's logo, for the website's footer. 900 by 300 pixels. | Nexxus Drako Multimedia, copied unchanged from nexxusdrako.au on 2026-12-23 |
| `nxd-fractal.svg` | The low-poly pattern, the design system's `lowpoly-gold.svg`. 500 by 500 units. | Nexxus Drako Multimedia, own work; added 2026-11-20 |

The engine does not embed or load these files; it builds and runs without
them. The website does not build without them.

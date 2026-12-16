# James campaign artwork

These images were generated for the README on 2026-11-15 using OpenAI's built-in image-generation tool. They are **concept artwork**, not screenshots, interface specifications, or validation evidence. Both are supplied under the repository's [MIT license](../../../LICENSE).

| Asset | Purpose | Dimensions | Format |
| --- | --- | --- | --- |
| [james-hero.webp](james-hero.webp) | Light product introduction with the lavender companion | 1672 × 941 | WebP, quality 90 |
| [james-inspect.webp](james-inspect.webp) | Dark editorial panel about inspectable context | 1672 × 941 | WebP, quality 90 |

Only file encoding changed after generation. No generated interface is presented as shipped software. Existing application screenshots in the parent directory are separate, unedited captures; see [source provenance](../../../PROVENANCE.md).

The campaign uses generous spacing, graphite and warm-white backgrounds, large typography, and the companion's lavender accent. The user requested an Apple-style presentation; these are original James compositions, with no Apple logo or product imagery and no implied affiliation.

## Generation prompts

### Product hero

```text
Use case: ads-marketing.
Create a finished premium product-launch hero banner for James, an open-source desktop AI companion by Vers3Dynamics. Landscape 16:9, approximately 2400x1350. Apple-style editorial restraint, sophisticated industrial-design campaign photography, spectacularly clean typography, generous negative space, believable studio lighting. Original James branding only; no Apple logo, no Apple device, no endorsement.
Backdrop: seamless warm-white to extremely pale silver studio cyclorama, subtle soft ground shadow. Left 48% is typography, right 52% is a beautifully crafted lavender octopus mascot rendered as a satin ceramic collectible sculpture. It has a rounded smooth mantle, two small white eyes with charcoal pupils, exactly eight separate elegantly curved short arms, warm intelligent calm expression, no mouth. It should feel like a quiet desk companion: sculptural and refined, not a busy cartoon. Muted lavender (#997dc7), restrained violet highlights, flawless but physically believable satin material. Shot with a premium medium-format product camera, front three-quarter angle, soft large area light. Octopus large but all arms fully within the composition, sitting on the studio floor. No pedestal, no UI, no screens, no charts, no random props, no particles, no floating icons, no lens flare, no excessive glow.
Text verbatim in crisp charcoal modern neo-grotesk typography, carefully typeset left, with plenty of margins:
Small brand at upper left: "VERS3DYNAMICS"
Large title: "James."
Large but smaller than title, below on two lines: "Intelligence." / "At your side."
Small subtitle below: "Your model. Your context. Your call."
No other text. Make the headline readable even when the image is displayed 850px wide. Premium publishing-ready composition. This is conceptual brand artwork, not an app screenshot.
```

### Inspectable context

```text
Use case: ads-marketing.
Create a second finished premium campaign banner for James, an open-source desktop AI companion by Vers3Dynamics. Landscape 16:9, approximately 2400x1350. Apple-style product storytelling with rigorous minimalist typography and extraordinary materials. Original brand artwork, no Apple logo, no device or app mockup.
Deep near-black graphite seamless studio background. Left 46% is oversized beautiful warm-white neo-grotesk typography in three deliberate lines, exact text:
"Ask."
"Inspect."
"Decide."
Small lavender eyebrow above: "JAMES"
Small warm-grey subtitle below the headline, exact: "A closer look at every answer."
Right 54% is an abstract physical sculpture symbolizing inspectable layers: three large thin, horizontal smoked-glass square slabs, slightly rounded corners, separated by small air gaps, floating in a precise elegant stack above a graphite tabletop. In each translucent slab, a few abstract short engraved lines suggest document text, but NO letters, numbers, icons or fake interface. Top slab slightly offset. Refined subtle violet light refracts along the glass edges, balanced by faint silver highlights. Premium macro product photography, dramatic controlled studio softboxes, physically realistic reflections, sharp beveled edges, understated texture, enough ambient visibility to see all slabs. One simple coherent object, strong scale and tactility. No sci-fi circuitry, arrows, network nodes, particles, busy backgrounds, neon clouds, shields, padlocks, technical charts, diagram claims, extra text or watermarks. Readable headline when displayed at 850px. This is conceptual marketing artwork about inspecting context, not technical evidence and not a screenshot.
```

## Web encoding

The generated PNGs were encoded without resizing or compositing:

```bash
magick hero-source.png -quality 90 james-hero.webp
magick inspect-source.png -quality 90 james-inspect.webp
```

At publication, the two WebP assets total approximately 205 KiB, compared with approximately 3.6 MiB for the generated PNGs. README alt text supplies the campaign wording and identifies each visual. Essential feature claims and download links remain readable Markdown outside the images.


## Can you see a sound?

**James × Freefall** · [Watch with sound](https://cdn.jsdelivr.net/gh/topherchris420/james@9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4) · [Download MP4](https://github.com/topherchris420/james/raw/9e00b7ee1796940b8ce371169449f3b77501d51f/docs/assets/marketing/james-live.mp4) · 48.5 seconds · 1080p · Stereo instrumental score, no dialogue

| Time | What happens |
| --- | --- |
| 0:00 | A note rings out. The words “Can you see a sound?” appear beside a metal instrument suspended in a field of stars. A line under the question starts to vibrate. |
| 0:04 | A close view shows golden grains of sand dancing on a vibrating plate. |
| 0:06 | The camera pulls back. At a higher note, the grains rise and settle into a more intricate violet pattern. |
| 0:11 | The overhead view becomes a notebook sketch. Trial A used a soft 220 Hz tone. Trial B used a loud 440 Hz tone. Red circles appear around “soft” and “loud.” |
| 0:15 | With `plate-notes.txt` attached, a user asks James, “Did a higher note change the pattern?” |
| 0:17 | James replies, “You changed both pitch and volume [S1:L1-L2]. Try the higher note again at the original volume.” |
| 0:21 | The request evidence view shows both lines of the attached notes. |
| 0:23 | Gold and teal waves cross beneath “Live guide · James × Freefall.” |
| 0:25 | A simulated experiment shows 220 Hz at 60 dB and 440 Hz at 75 dB. In James, the question is “What does this button say?” The local model describes the experiment instead of reading the button. |
| 0:27 | The pointer draws a box around the button in the live guide preview. |
| 0:29 | The selected area fills the preview. James reads “Match levels.” |
| 0:32 | The operator clicks the button in the simulation. Both levels now read 60 dB. The button changes to “Run comparison.” |
| 0:34 | James reads “Run comparison” in the same area without another question. |
| 0:36 | Two waves show the same amplitude with different spacing. “Same level. Different pitch.” |
| 0:39 | “What would you try next?” A wave of gold particles turns violet and gathers into the shape of the James octopus. |
| 0:44 | The lavender octopus waves and winks. The closing title presents James, the open-source local research companion from Vers3Dynamics, in developer preview. |

### How the film was made

The sand patterns are illustrations. The first chat uses a scripted response in the James test harness. The [live guide](../../FREEFALL.md#live-guide) sequence uses a recording of the native Linux development build on a virtual display. A local SmolVLM-500M-Instruct model (Q8_0, llama.cpp) produced the replies shown, including the initial miss. The two-tone simulation is a test window. A test driver supplied the operator’s drag and click. James only read the selected area. The edit adds a visible pointer, crops the recording and shortens waits.

[Freefall at 9f629e4](https://github.com/walidboulanouar/freefall/tree/9f629e494186bab87a19731037c3d03981a15d91) captured the simulation through MSS. The recording harness supplied a Python session directly to the MCP server because the test environment blocked the usual Unix control socket. This example illustrates one run. Timing and model accuracy can vary.

The README’s [silent preview](james-live.webp) starts at the live guide and loops through the ending. The [poster](james-live.jpg) is for viewers who prefer reduced motion. The full film uses H.264 video at 24 fps and stereo AAC. The player link uses jsDelivr for the `video/mp4` content type. The download points to the same Git revision.

- Media commit `9e00b7ee1796940b8ce371169449f3b77501d51f`
- MP4 SHA-256 `164f3d1f020267f6a7f5db274cbf5fd3faeadfed68b4fd46f98dd78de7b7217e`

### Original film

[▶ Watch with sound](https://cdn.jsdelivr.net/gh/topherchris420/james@48f19f8c6beecfa76347d342322b86565a20dee4/docs/assets/marketing/james-film.mp4) · 32.5 seconds · 1080p · Original instrumental score, no dialogue

The original cut goes directly from the evidence view to “What would you try next?” at 0:23. The octopus appears at 0:28.

The instrument is a fictional 3D model made for this film. The closing animation uses the project’s [Blender sculpture](../../../scripts/render-companion.py). The original 4K animation was rendered at 24 frames per second. The [original silent loop](james-film.webp) and [original poster](james-film.jpg) remain available.

Original MP4 SHA-256 `047014f2a4dd92b71912f0efedc26eb580d6f5cbafeccbd9a38a34dec3a05015`.

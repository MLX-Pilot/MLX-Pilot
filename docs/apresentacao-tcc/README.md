# MLX Pilot final capstone presentation

English · [Português (Brasil)](README.pt-BR.md)

Open [index.html](index.html) in a browser. To present from another computer, copy or extract the entire folder and open the HTML there. The 18 slides, fonts, screenshots, 13 videos, and notebook examples work offline. External links require an internet connection. The capstone materials are in Portuguese.

## Downloads

- [PDF](MLX-Pilot-TCC-final.pdf) with all 18 static slides.
- [PowerPoint](MLX-Pilot-TCC-final.pptx) with editable text, presenter notes, and 13 embedded videos. Open it in PowerPoint's presentation mode to play the videos.

## Presentation mode

| Key | Action |
| --- | --- |
| ← / →, Page Up / Page Down | Previous or next slide |
| Space | Advance when the presentation has focus |
| Home / End | First or last slide |
| G | Slide overview |
| N | Presenter notes |
| F | Full screen |
| ? | Help |
| Esc | Close a dialog or the notes |

Select the round play button on a screenshot to open the video. Each clip has Portuguese captions and a visual description below the player. Close the video to continue. On small screens, scroll if needed. For a static copy, print from the browser with background graphics enabled.

Slides 2 and 3 recap the October presentation. Slides 4–9 cover the November delivery. Slides 10–12 show the development versions of Studio and Reading Notes. Slides 13 and 14 show GPT‑6.2 Sol in the Agent and a read-only tool call. Slides 15–17 cover the published releases and validation results. Slide 9 links to the Studio exports. The presenter notes describe the context of each recording.

The [sources and credits](FONTES-E-CREDITOS.md) document the origin of the materials and the test environments.

## GPT‑6.2 Sol demonstration

On December 6, **GPT‑6.2 Sol · High** called `list_dir` in read-only mode and identified the presentation's PDF and PowerPoint files. The videos show model selection, the request and response, and the tool call record. [Model selection](index.html#slide-sol-alto-modelo) · [Read-only query](index.html#slide-sol-alto-ferramenta)

To reproduce the demo, use a development build that includes the integration. In the recorded build, the account connection was under **Agente → Configurações → Runtime & Políticas → Configurar plano ChatGPT**. Select the ChatGPT plan as provider and GPT‑6.2 Sol with high reasoning effort. In a new session, ask the agent to use `list_dir` to list `docs/apresentacao-tcc` and identify the presentation formats.

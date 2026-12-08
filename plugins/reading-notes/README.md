# Reading Notes

[Português do Brasil](README.pt-BR.md)

Reading Notes searches Open Library and creates an editable reading notebook in Presentation Studio. The initial layout uses catalog metadata and requires no AI model.

## Build and install

```sh
npm ci
npm run build
npm test
npm run pack
```

The build requires `extism-js` on your `PATH`. Install `reading_notes-1.1.0.mlxplugin.json` from the Plugins panel. To update an earlier installation, install the new package and review its permissions again. Enable the plugin, authorize the HTTPS service `open_library`, and allow document creation in the plugin settings.

Enter a research topic, then choose **Search books** or **Create reading notebook**. Creating a notebook queries the catalog again, so the results can change between requests. The project appears in Presentation Studio as `Reading: <topic>` in English or `Leituras: <tema>` in Brazilian Portuguese. The plugin follows the app language when opened and when you change it. The tool also returns the project `id`, `title`, `revision`, and source `books`.

## Notebook contents

- A 16:9 cover with the research topic, the number of records found, and the catalog name.
- Numbered reference pages in catalog order. Two references share a page when their titles and authors fit. Longer references use a full page with a separate metadata row.
- A reading guide with three steps: choose the edition, record evidence, and write your own synthesis.
- A brief and slide notes with titles, authors, the first recorded publication year, and full source URLs. Reference cards use shorter source labels for readability.

The notebook uses light paper and dark green, Georgia typography, editable elements, and staggered entrances. One to five references produce three to seven slides. The compositor fits every element to a 1280 × 720 canvas. Search results and tool responses preserve catalog order, limit titles and author lines to 160 code points, and include up to three authors. Record the edition you actually read in the notes.

The layout adapts the fixed canvas and staggered entrances from [frontend-slides](https://github.com/zarazhangrui/frontend-slides) and the content-aware pagination and slide notes from [html-slides](https://github.com/bluedusk/html-slides). The notebook uses native Presentation Studio elements for editing and export.

The plugin assembles the notebook before writing it, then applies the slide changes as one revision-checked batch. Creation and editing are separate host calls. A permission, transport, or storage failure after creation can leave an empty project that you can remove in Studio. The plugin creates a new project for each notebook.

## Edit and export

Open the project in Studio. Select an element to edit it in the inspector or drag it on the canvas. Use **Code and validation** to edit the structured document. In chat, choose an available model and ask it to preserve source information, for example, “Reorganize these references into a research presentation. Keep the authors, years, and URLs. Use only the catalog metadata.” The initial notebook is available without chat.

Add your verified quotations, page numbers, and reading notes before asking for a synthesis. PDF and PPTX are static exports. HTML preserves the animations and plays offline. Full source URLs stay in the project brief and notes.

## Tools and permissions

- `search_books({query})` reads the Open Library catalog through the `open_library` service.
- `create_reading_brief({query})` uses the catalog results to create and edit a new document through `documents.create` and `documents.edit`.

The plugin declares `network:request`, `documents:read`, and `documents:write`. The optional tool parameter `language` accepts `en` or `pt-BR`. The app sends its selected language. The catalog titles, authors, and user query keep their original text. The user authorizes the catalog service and document creation separately. No API key or direct filesystem access is required.

`npm test` covers SDK transport fixtures, composition, metadata, Unicode, document limits, and Studio diagnostics. These synthetic Node fixtures do not measure WASM fuel consumption. Before distributing a package, also create a notebook in a disposable daemon using the compiled plugin with service and creation permissions enabled. Check a common topic and one with Unicode, then inspect the pages and full source details. The compositor caches glyph and word measurements to fit the existing runtime fuel limit.

import { createFrontendClient } from "@mlx-pilot/plugin-sdk";
import type { Book, ReadingLanguage } from "./brief";

const host = createFrontendClient();
const form = document.querySelector<HTMLFormElement>("#search-form")!;
const query = document.querySelector<HTMLInputElement>("#query")!;
const status = document.querySelector<HTMLElement>("#status")!;
const results = document.querySelector<HTMLElement>("#results")!;
const buttons = [...document.querySelectorAll<HTMLButtonElement>("button")];
const copy = {
  en: {
    heading: "Create a reading notebook",
    intro: "Find books in Open Library and create an editable notebook with formatted references and full source details.",
    topic: "Research topic",
    placeholder: "e.g., sustainable design",
    search: "Search books",
    create: "Create reading notebook",
    results: "Search results",
    projects: "View authorized projects",
    permission: "Allow document creation in this plugin’s settings to create a notebook.",
    open: "Open the notebook in Presentation Studio to edit it on the canvas, in code, or through chat, and export it as PDF, PPTX, or HTML.",
    loading: "Loading…",
    empty: "No books found.",
    bookCount: (n: number) => `${n} ${n === 1 ? "book found" : "books found"}.`,
    created: (title: string) => `Notebook created: ${title}. Open it in Presentation Studio to edit the cover, references, and reading guide. Full sources are in the notes.`,
    detail: (slides: number, revision: number) => `${slides} ${slides === 1 ? "slide" : "slides"} · revision ${revision}`,
    projectCount: (n: number) => `${n} ${n === 1 ? "project available" : "projects available"} to this plugin.`,
  },
  "pt-BR": {
    heading: "Crie um caderno de leitura",
    intro: "Encontre livros na Open Library e crie um caderno editável com referências diagramadas e fontes completas.",
    topic: "Tema da pesquisa",
    placeholder: "Ex.: design sustentável",
    search: "Pesquisar livros",
    create: "Criar caderno de leitura",
    results: "Resultados da pesquisa",
    projects: "Ver projetos autorizados",
    permission: "Permita a criação de documentos nas configurações deste plugin para criar um caderno.",
    open: "Abra o caderno no Presentation Studio para editar na tela, pelo código ou pelo chat e exportar em PDF, PPTX ou HTML.",
    loading: "Consultando…",
    empty: "Nenhum livro encontrado.",
    bookCount: (n: number) => `${n} ${n === 1 ? "livro encontrado" : "livros encontrados"}.`,
    created: (title: string) => `Caderno criado: ${title}. Abra-o no Presentation Studio para editar a capa, as referências e o roteiro de leitura. As fontes completas estão nas notas.`,
    detail: (slides: number, revision: number) => `${slides} ${slides === 1 ? "slide" : "slides"} · revisão ${revision}`,
    projectCount: (n: number) => `${n} ${n === 1 ? "projeto acessível" : "projetos acessíveis"} a este plugin.`,
  },
};

type Copy = typeof copy.en;
type StaticCopy = { [Key in keyof Copy]: Copy[Key] extends string ? Key : never }[keyof Copy];
type Project = Awaited<ReturnType<typeof host.documents.list>>[number];
let busy = false;
let language: ReadingLanguage = "en";
let currentStatus: (messages: Copy) => string = () => "";
let shownProjects: Project[] | null = null;

function report(message: (messages: Copy) => string) {
  currentStatus = message;
  status.textContent = currentStatus(copy[language]);
}

function applyLanguage(locale: string) {
  language = locale.toLowerCase().startsWith("pt") ? "pt-BR" : "en";
  document.documentElement.lang = language;
  const messages = copy[language];
  for (const node of document.querySelectorAll<HTMLElement>("[data-copy]")) {
    node.textContent = messages[node.dataset.copy as StaticCopy];
  }
  query.placeholder = messages.placeholder;
  results.setAttribute("aria-label", messages.results);
  if (shownProjects) showProjects(shownProjects);
  status.textContent = currentStatus(messages);
}

function showBooks(books: Book[]) {
  shownProjects = null;
  results.replaceChildren(
    ...books.map((book) => {
      const article = document.createElement("article");
      const title = document.createElement("h2");
      title.textContent = book.title;
      const author = document.createElement("p");
      author.textContent = `${book.author}${book.year === null ? "" : ` · ${book.year}`}`;
      const source = document.createElement("p");
      source.className = "source";
      source.textContent = book.source;
      article.append(title, author, source);
      return article;
    }),
  );
}

function showProjects(projects: Project[]) {
  shownProjects = projects;
  results.replaceChildren(
    ...projects.map((project) => {
      const article = document.createElement("article");
      const title = document.createElement("h2");
      title.textContent = project.title;
      const detail = document.createElement("p");
      detail.textContent = copy[language].detail(project.slides, project.revision);
      article.append(title, detail);
      return article;
    }),
  );
}

async function run(action: () => Promise<void>) {
  if (busy) return;
  busy = true;
  buttons.forEach((button) => { button.disabled = true; });
  report((messages) => messages.loading);
  try {
    await action();
  } catch (error) {
    report(() => error instanceof Error ? error.message : String(error));
  } finally {
    busy = false;
    buttons.forEach((button) => { button.disabled = false; });
  }
}

function searchBooks() {
  if (!form.reportValidity()) return;
  void run(async () => {
    const response = await host.invoke<{ books: Book[] }>("search_books", {
      query: query.value.trim(), language,
    });
    showBooks(response.books);
    report((messages) => response.books.length ? messages.bookCount(response.books.length) : messages.empty);
  });
}
document.querySelector<HTMLButtonElement>("#search")!.onclick = searchBooks;
form.onsubmit = (event) => event.preventDefault();
query.onkeydown = (event) => {
  if (event.key !== "Enter" || event.isComposing) return;
  event.preventDefault();
  searchBooks();
};
document.querySelector<HTMLButtonElement>("#create")!.onclick = () => {
  if (!form.reportValidity()) return;
  void run(async () => {
    const response = await host.invoke<{ title: string; books: Book[] }>(
      "create_reading_brief",
      { query: query.value.trim(), language },
    );
    showBooks(response.books);
    report((messages) => messages.created(response.title));
  });
};
document.querySelector<HTMLButtonElement>("#projects")!.onclick = () => {
  void run(async () => {
    const projects = await host.documents.list();
    showProjects(projects);
    report((messages) => messages.projectCount(projects.length));
  });
};
applyLanguage(document.documentElement.lang);
window.addEventListener("message", (event) => {
  if (event.source === window.parent && event.data?.channel === "mlx-plugin-v1" &&
      event.data.type === "locale" && typeof event.data.locale === "string")
    applyLanguage(event.data.locale);
});
window.addEventListener("pagehide", () => host.dispose(), { once: true });

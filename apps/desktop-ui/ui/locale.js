(() => {
  const languages = ["en-US", "pt-BR"];
  const preferenceKey = "mlxPilotLanguage";
  const fromUrl = new URL(window.location.href).searchParams.get("lang");
  let saved;
  try {
    saved = localStorage.getItem(preferenceKey);
  } catch {
    // The URL can carry the preference when persistent storage is unavailable.
  }
  const language = [fromUrl, saved].find((value) => languages.includes(value)) || languages[0];
  const catalog = globalThis.MLXPilotLocaleCatalog || {};
  document.documentElement.lang = language;

  function createTranslator(namespace, fallbackCatalog = {}) {
    const translations = catalog[namespace] || fallbackCatalog;
    const text = translations.text || translations;
    const translate = (message) =>
      language === "pt-BR" && Object.hasOwn(text, message)
        ? text[message]
        : message;

    return (message, ...values) => {
      if (typeof message === "string") return translate(message);
      // Match the full template so punctuation and unchanged parts are unambiguous.
      const translated = language === "pt-BR"
        ? translations.templates?.[JSON.stringify(message)]
        : null;
      return message.reduce(
        (result, part, index) =>
          result + (index ? String(values[index - 1]) : "") + (translated?.[index] ?? part),
        "",
      );
    };
  }

  function localizePage() {
    if (language === "en-US") {
      const startupLabels = {
        "startup-cancel": "Cancel",
        "startup-open": "Continue while runtimes prepare",
        "startup-retry": "Retry",
        "runtime-retry": "Retry",
      };
      for (const [id, label] of Object.entries(startupLabels)) {
        const button = document.getElementById(id);
        if (button) button.textContent = label;
      }
    }
    if (language === "pt-BR") {
      const translate = createTranslator("index");
      const roots = [document.body, ...Array.from(document.querySelectorAll("template"), template => template.content)];
      for (const root of roots) {
        const textNodes = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
          acceptNode(node) {
            return node.parentElement?.closest("script, style, [data-native-language]")
              ? NodeFilter.FILTER_REJECT
              : NodeFilter.FILTER_ACCEPT;
          },
        });
        for (let node = textNodes.nextNode(); node; node = textNodes.nextNode()) {
          const value = node.nodeValue;
          const original = value.trim();
          const translated = translate(original);
          if (translated !== original) node.nodeValue = value.replace(original, () => translated);
        }
        const attributes = ["aria-label", "title", "placeholder", "alt", "data-prompt", "data-agent-prompt"];
        for (const element of root.querySelectorAll(attributes.map((name) => `[${name}]`).join(","))) {
          for (const attribute of attributes) {
            const original = element.getAttribute(attribute);
            if (original !== null) element.setAttribute(attribute, translate(original));
          }
        }
      }
    }

    const selector = document.getElementById("desktop-language");
    if (!selector) return;
    selector.value = language;
    selector.addEventListener("change", () => {
      const next = selector.value;
      if (!languages.includes(next) || next === language) return;
      const url = new URL(window.location.href);
      try {
        localStorage.setItem(preferenceKey, next);
        url.searchParams.delete("lang");
      } catch {
        url.searchParams.set("lang", next);
      }
      if (url.href === window.location.href) window.location.reload();
      else window.location.replace(url);
    });
  }

  globalThis.MLXPilotLocale = Object.freeze({ language, createTranslator });
  // Loaded after the static interface and before the application renders user data.
  localizePage();
})();

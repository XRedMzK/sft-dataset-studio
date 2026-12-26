import { useEffect, useState } from "react";
import { Copy, FilePlus2, LayoutTemplate, Pencil, Plus, Save, Trash2 } from "lucide-react";
import { parse } from "lossless-json";
import { pretty, jsonProblem } from "../editor/codec";
import type { Template } from "../../lib/advanced";
import { Modal, Footer } from "../datasets/Common";
import type { Screen } from "./Advanced";

type Draft = { id: string | null; revision: string | null; name: string; json: string };
function display(s: string) {
  try {
    return pretty(parse(s));
  } catch {
    return s;
  }
}
export function Templates({ target, ctl, open }: Screen) {
  const [list, setList] = useState<Template[]>([]);
  const [draft, setDraft] = useState<Draft>();
  const [remove, setRemove] = useState<Template>();
  const reload = async () => {
    const v = await ctl.request({ op: "advanced.templates" });
    if (v) setList(v);
  };
  useEffect(() => {
    void reload();
  }, []);
  const close = () => {
    setDraft(undefined);
    setRemove(undefined);
    ctl.setError("");
  };
  async function edit(id: string, copy: boolean, blank = false) {
    const v = await ctl.request({ op: "advanced.template", id });
    if (!v) return;
    setDraft({
      id: copy ? null : id,
      revision: copy ? null : v.template.revision,
      name: blank ? "" : copy ? v.template.name + " · копия" : v.template.name,
      json: display(v.json),
    });
  }
  async function save() {
    if (!draft) return;
    const error = jsonProblem(draft.json, true);
    if (error) {
      ctl.setError(error);
      return;
    }
    if (await ctl.request({ op: "advanced.save", ...draft })) {
      close();
      await reload();
      ctl.setNotice("Шаблон сохранён");
    }
  }
  async function destroy() {
    if (
      remove?.revision &&
      (await ctl.request({ op: "advanced.delete", id: remove.id, revision: remove.revision }))
    ) {
      close();
      await reload();
      ctl.setNotice("Шаблон удалён");
    }
  }
  async function create(item: Template) {
    const dataset = target.dataset;
    if (!dataset) return;
    const id = await ctl.request({ op: "advanced.create", dataset, id: item.id });
    if (id) open({ id, datasetId: dataset, datasetName: target.name ?? "", sequence: 0 });
  }
  return (
    <>
      <div className="dm-row between">
        <h1>Шаблоны примеров</h1>
        <div className="dm-row">
          {target.current && (
            <button
              className="dm-btn"
              onClick={() =>
                setDraft({ name: "", id: null, revision: null, json: display(target.current!) })
              }
            >
              <Save />
              Сохранить текущий пример
            </button>
          )}
          <button className="dm-btn primary" onClick={() => void edit("basic", true, true)}>
            <Plus />
            Новый шаблон
          </button>
        </div>
      </div>
      {!target.dataset && <p>Для создания примера откройте инструменты из нужного корпуса.</p>}
      {[true, false].map((custom) => {
        const items = list.filter((t) => !!t.revision === custom);
        return (
          !!items.length && (
            <section className="dm-stack" key={String(custom)}>
              <h2>
                {custom ? "Мои шаблоны" : "Встроенные"} · {items.length}
              </h2>
              <div className="dm-grid">
                {items.map((t) => (
                  <article key={t.id} className="dm-card">
                    <div className="dm-row between">
                      <div className="dm-mark">
                        <LayoutTemplate />
                      </div>
                      <div className="dm-row">
                        {t.revision && (
                          <button
                            className="dm-icon"
                            title="Изменить"
                            aria-label={"Изменить " + t.name}
                            onClick={() => void edit(t.id, false)}
                          >
                            <Pencil />
                          </button>
                        )}
                        <button
                          className="dm-icon"
                          title="Дублировать"
                          aria-label={"Дублировать " + t.name}
                          onClick={() => void edit(t.id, true)}
                        >
                          <Copy />
                        </button>
                        {t.revision && (
                          <button
                            className="dm-icon"
                            title="Удалить"
                            aria-label={"Удалить " + t.name}
                            onClick={() => setRemove(t)}
                          >
                            <Trash2 />
                          </button>
                        )}
                      </div>
                    </div>
                    <h2>{t.name}</h2>
                    <button
                      className="dm-btn"
                      disabled={!target.dataset}
                      aria-label={"Создать пример · " + t.name}
                      onClick={() => void create(t)}
                    >
                      <FilePlus2 />
                      Создать пример
                    </button>
                  </article>
                ))}
              </div>
            </section>
          )
        );
      })}
      {draft && (
        <Modal title={draft.id ? "Изменить шаблон" : "Новый шаблон"} ctl={ctl} close={close}>
          <form
            className="dm-stack"
            onSubmit={(e) => {
              e.preventDefault();
              void save();
            }}
          >
            <label className="dm-field">
              Название шаблона
              <input
                required
                value={draft.name}
                onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              />
            </label>
            <p>
              Проверьте текст и метаданные. Копия сохранит содержимое всех блоков. Заполнители можно
              оставить обычным текстом.
            </p>
            <label className="dm-field">
              Структура Example v1
              <textarea
                rows={13}
                spellCheck={false}
                className="dm-mono"
                value={draft.json}
                onChange={(e) => setDraft({ ...draft, json: e.target.value })}
              />
            </label>
            <Footer cancel={close} action="Сохранить шаблон" disabled={!draft.name.trim()} />
          </form>
        </Modal>
      )}
      {remove && (
        <Modal title="Удалить шаблон?" ctl={ctl} close={close}>
          <p>«{remove.name}» будет удалён. Созданные примеры сохранятся.</p>
          <Footer cancel={close} action="Удалить шаблон" danger onApply={() => void destroy()} />
        </Modal>
      )}
    </>
  );
}

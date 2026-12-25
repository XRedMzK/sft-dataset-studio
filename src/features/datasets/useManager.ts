import { useEffect, useRef, useState } from "react";
import { desktopWindow } from "../../lib/editor";
import { run, stop, type Action, type Op, type Output, type Progress } from "../../lib/datasets";

const errors: Record<string, string> = {
  cancelled: "Операция отменена. Данные не изменены.",
  conflict: "Записи изменились в другом окне. Обновите список и выберите примеры заново.",
  collision: "В целевом корпусе уже есть такой ID. Операция отменена целиком.",
  fileChanged: "Файл изменился после анализа. Повторите выбор файла.",
  extension: "При сохранении укажите расширение .jsonl.",
  noFile: "Выберите доступный локальный файл ещё раз.",
  io: "Ошибка файла. Проверьте права доступа и свободное место.",
  busy: "Другая операция ещё выполняется.",
  invalid: "Проверьте структуру данных и формат метаданных.",
  reportStorage:
    "Не удалось открыть хранилище отчётов validation.sqlite3. Проверьте файл и его версию.",
  profile: "Профиль несовместим с этой версией. Выберите профиль и запустите полную проверку.",
  staleReport: "Отчёт изменился. Обновите результаты.",
  reportExtension: "Укажите расширение файла выбранного формата отчёта.",
  emptySelection: "Выберите хотя бы один пример.",
  emptyTag: "Укажите тег.",
  sameTarget: "Выберите другой корпус.",
  name: "Введите название.",
  failed: "Операция не выполнена. Проверьте доступ к базе и свободное место.",
};
const tasks: Partial<Record<Op, string>> = {
  validate: "Проверка примеров и сводка",
  recheck: "Проверка изменений и сводка",
  exportReport: "Сохранение отчёта",
  validationIssues: "Поиск замечаний",
  validationInfo: "Загрузка отчёта",
  analyze: "Анализ JSONL",
  import: "Импорт",
  export: "Экспорт",
  clone: "Дублирование корпуса",
  delete: "Удаление корпуса",
  find: "Поиск совпадений",
  apply: "Изменение примеров",
  keep: "Удаление копий",
  statistics: "Подсчёт статистики",
  page: "Запрос к SQLite",
  select: "Выбор примеров",
};
let serial = 0;
export function useManager() {
  const current = useRef<number | null>(null);
  const [activity, setActivity] = useState<{
    name: string;
    progress?: Progress;
    stopping?: boolean;
  }>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const cancel = () => {
    if (current.current === null) return;
    setActivity((a) => a && { ...a, stopping: true });
    void stop(current.current).catch(() => setError("Не удалось передать запрос на отмену."));
  };
  useEffect(() => {
    let off: (() => void) | undefined;
    let disposed = false;
    void desktopWindow()
      .then(async (win) => {
        if (disposed) return;
        const unbind = await win.onCloseRequested((e) => {
          if (current.current !== null) {
            e.preventDefault();
            cancel();
          }
        });
        if (disposed) unbind();
        else off = unbind;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      off?.();
    };
  }, []);
  async function request<K extends Op>(action: Action<K>): Promise<Output<K> | undefined> {
    if (current.current !== null) return;
    const id = ++serial;
    current.current = id;
    const name = tasks[action.op] ?? "Выполняется операция";
    setActivity({ name });
    setError("");
    setNotice("");
    try {
      return await run<K>(id, action, (p) => {
        if (id === current.current) setActivity((a) => a && { ...a, progress: p });
      });
    } catch (err) {
      const code = String(err);
      const msg = code.startsWith("line:")
        ? "Строка " + code.split(":")[1] + " · " + code.split(":")[2]
        : (errors[code] ?? errors.failed!);
      setError(msg);
    } finally {
      current.current = null;
      setActivity(undefined);
    }
  }
  return { request, activity, error, notice, setNotice, setError, cancel };
}
export type Controller = ReturnType<typeof useManager>;

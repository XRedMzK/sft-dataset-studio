import { issues } from "../../lib/ai";
import { useEffect, useRef, useState } from "react";
import { desktopWindow } from "../../lib/editor";
import { run, stop, type Action, type Op, type Output, type Progress } from "../../lib/datasets";

const errors: Record<string, string> = {
  ...issues,
  qualitySettings:
    "Проверьте пороги, уникальность категорий и цели. Сумма долей в одной группе не должна превышать 100 %.",
  qualitySize:
    "Сократите выборку до указанного лимита. Для эмбеддингов нужно от 2 до 512 примеров.",
  cancelled: "Операция отменена. Данные не изменены.",
  conflict: "Записи изменились в другом окне. Обновите список и выберите примеры заново.",
  collision: "В целевом корпусе уже есть такой ID. Операция отменена целиком.",
  fileChanged: "Источник изменился после анализа. Проверьте данные и повторите анализ.",
  key: "Укажите два разных непустых ключа.",
  keyCollision: "В записи уже есть оба ключа. Переименование отменено.",
  exampleCount: "Количество примеров не совпадает с заголовком.",
  mapping: "Проверьте названия полей и ролей. Они должны быть уникальными в своей группе.",
  conversionExpired: "Повторите анализ перед записью.",
  sameFile: "Выберите другой файл, чтобы сохранить источник.",
  incompatible: "Выберите другой формат или стратегию.",
  confirmLoss: "Подтвердите возможную потерю данных.",
  databasePath: "Выберите путь за пределами рабочей базы.",
  snapshot: "Не удалось проверить целостность снимка.",
  extensionFields: "В расширении Studio есть неизвестные поля. Оригинал сохранён без изменений.",
  extensionChanged: "Видимые поля не совпадают с расширением Studio.",
  sourceSchema: "Запись не соответствует выбранной схеме.",
  unknownFormat: "Формат не распознан. Выберите профиль вручную.",
  line_limit: "Длина записи превышает 8 МиБ.",
  textStructure: "Поле text не содержит распознаваемого диалога.",
  duplicate_id: "Повторяется ID примера.",
  toolLink: "Не удалось однозначно определить связанный вызов.",
  invalid_json: "Некорректный JSON или неполная запись.",
  utf8: "Некорректный UTF-8.",
  extension: "Укажите расширение выбранного формата файла.",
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
  "quality.scan": "Анализ корпуса и поиск совпадений",
  "quality.assess": "AI-проверка примеров",
  "quality.preview": "Подготовка запросов к модели",
  "ai.start": "Генерация кандидатов",
  "ai.preview": "Подготовка запросов",
  "ai.probe": "Проверка подключения",
  "ai.accept": "Сохранение проверенных блоков",
  "advanced.file": "Проверка файла и подготовка результата",
  "advanced.dataset": "Анализ совместимости",
  "advanced.commit": "Проверка источника и запись",
  "advanced.stats": "Расчёт статистики",
  "advanced.snapshot": "Создание снимка",
  "advanced.restore": "Восстановление версии",
  "advanced.compare": "Сравнение версий",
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
      const reason = code.split(":").slice(2).join(":");
      const msg = code.startsWith("line:")
        ? (action.op === "advanced.file" ? "Запись " : "Строка ") +
          code.split(":")[1] +
          " · " +
          (errors[reason] ?? reason)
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

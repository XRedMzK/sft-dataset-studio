use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
    Info,
    Off,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Off => "off",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Rule {
    pub code: &'static str,
    pub category: &'static str,
    pub levels: [Level; 3],
    pub title: &'static str,
    pub description: &'static str,
    pub suggestion: &'static str,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    General,
    Reasoning,
    Agentic,
    Custom,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub kind: Preset,
    pub rules: BTreeMap<String, Level>,
    pub message_limit: usize,
    pub example_limit: usize,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            kind: Preset::General,
            rules: BTreeMap::new(),
            message_limit: 8192,
            example_limit: 32768,
        }
    }
}
impl Profile {
    pub fn preset(kind: Preset) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
    pub fn level(&self, rule: Rule) -> Level {
        let index = match self.kind {
            Preset::General => 0,
            Preset::Reasoning => 1,
            Preset::Agentic => 2,
            Preset::Custom => return self.rules.get(rule.code).copied().unwrap_or(rule.levels[0]),
        };
        rule.levels[index]
    }
    pub fn valid(&self) -> bool {
        self.message_limit > 0
            && self.example_limit > 0
            && (self.kind == Preset::Custom
                || (self.rules.is_empty() && *self == Self::preset(self.kind)))
            && self
                .rules
                .keys()
                .all(|key| RULES.iter().any(|r| r.code == key))
    }
}

// One catalog drives diagnostics, profile defaults and UI settings.
// Columns are General, Reasoning and Agentic respectively.
macro_rules! catalog {
    ($($id:ident $category:ident $a:ident $b:ident $c:ident $title:literal $detail:literal $help:literal)*) => {
       $(pub const $id:Rule=Rule{code:stringify!($id),category:stringify!($category),
        levels:[Level::$a,Level::$b,Level::$c],title:$title,description:$detail,suggestion:$help};)*
       pub const RULES:&[Rule]=&[$($id),*];
    }
}
catalog! {
STR001 structural Error Error Error "Некорректный JSON" "Нарушен синтаксис JSON или повторяется ключ объекта." "Проверьте синтаксис и уникальность ключей."
STR002 structural Error Error Error "Версия записи" "Поддерживается только schema_version 1." "Проверьте версию источника и формат записи."
STR003 structural Error Error Error "Обязательное поле" "В объекте нет обязательного поля схемы v1." "Добавьте поле указанного типа."
STR004 structural Error Error Error "Неверная структура" "Тип значения или вложенность не соответствует контракту v1." "Сверьте поле со схемой Studio v1."
STR005 structural Error Error Error "Идентификатор" "Идентификатор пуст или состоит из пробелов." "Укажите непустой устойчивый ID."
STR006 structural Error Error Error "Повтор ID" "Идентификатор хода или блока уже занят в этом примере." "Проверьте уникальность ID ходов и блоков."
STR007 structural Error Error Error "Чужой корпус" "dataset_id не соответствует выбранному корпусу." "Проверьте принадлежность примера."
STR008 structural Error Error Error "Метаданные" "Поле meta должно содержать JSON-объект." "Проверьте тип метаданных по указанному адресу."
STR009 structural Error Error Error "Повреждён известный блок" "Данные блока известной версии не соответствуют его типу." "Сверьте обязательные поля data с версией блока."
STR010 structural Info Info Info "Неизвестный блок" "Для пары kind и version нет встроенной интерпретации. Данные сохранены как Opaque." "Уточните поддержку этого типа в целевом формате."
STR011 structural Error Error Error "Пустой пример" "В примере нет ни одного блока." "Проверьте состав ходов и блоков."
STR012 structural Warning Warning Warning "Пустой ход" "В ходе отсутствуют блоки." "Проверьте, нужен ли этот ход."
STR013 structural Error Error Error "Повреждение хранилища" "Строки записи не удалось собрать в корректное дерево v1." "Проверьте целостность базы на копии."
TXT001 content Error Error Error "Пустой User" "В сообщении User отсутствует содержимое." "Проверьте текст или вложения пользователя."
TXT002 content Error Error Error "Пустой Assistant" "Ответ не содержит текста, вызова инструмента или другого полезного блока." "Проверьте наличие ответа."
TXT003 content Error Error Error "Пустой Thinking" "Поле text блока Thinking пусто после удаления пробелов по краям." "Проверьте этот блок вручную."
TXT004 content Warning Warning Warning "Длинное сообщение" "Сумма длин текстовых блоков хода превышает порог профиля." "Сверьте длину с допустимым контекстом."
TXT005 content Warning Warning Warning "Повтор сообщения" "В той же области ранее встречался дословно тот же текст той же роли." "Сравните сообщения в контексте диалога."
TXT006 content Error Error Error "Некорректный Unicode" "Обнаружена некорректная последовательность UTF-8 или несогласованная суррогатная пара." "Проверьте кодировку и экранирование строки."
TXT007 content Info Info Info "Пустые метаданные" "Объект meta пуст, содержит пустое имя или только null, пустые строки и контейнеры." "Проверьте имена и значения полей."
TXT008 content Warning Warning Warning "Повтор текста" "Три одинаковые непустые строки подряд или один непробельный символ подряд не менее 16 раз." "Проверьте повторяющийся участок текста."
TXT009 content Info Info Info "Необычный порядок блоков" "В одном ходе Thinking следует за непустым текстом ответа." "Проверьте порядок блоков и назначение каналов."
TXT010 content Info Info Info "Пустой фрагмент" "Текстовый фрагмент не содержит непробельных символов." "Проверьте необходимость пустого блока."
DIA001 conversation Warning Warning Warning "Ответ до запроса" "В основной части перед этим ходом Assistant нет User." "Уточните, относится ли ответ к истории."
DIA002 conversation Warning Warning Warning "Повторный ответ" "Между двумя ответами Assistant нет нового запроса или результата инструмента." "Проверьте, нужно ли разделять ответы."
DIA003 conversation Warning Warning Warning "Запрос без ответа" "До следующего запроса или конца основной части не найден ответ Assistant." "Проверьте завершённость диалога."
DIA004 conversation Info Info Info "Необычный переход" "Несколько запросов подряд, поздняя системная инструкция или неизвестная роль." "Проверьте последовательность ролей."
DIA005 conversation Warning Warning Warning "История после начала диалога" "Ход history идёт после main." "Проверьте область и позицию этого хода."
DIA006 conversation Info Info Info "Несколько System" "В примере более одного системного хода." "Проверьте назначение каждой инструкции."
DIA007 conversation Info Warning Warning "Thinking без контекста" "Перед Thinking нет непустого запроса, инструкции, контекста или результата." "Проверьте связанные сообщения и область."
DIA008 conversation Info Info Info "Нет основной части" "Все ходы относятся к истории." "Проверьте границу history и main."
DIA009 conversation Off Warning Off "Ответ без Thinking" "В текстовом ответе Assistant основной части нет блока Thinking." "Проверьте требования выбранного профиля."
DIA010 conversation Warning Warning Warning "Необычная роль Thinking" "Thinking находится вне хода Assistant." "Уточните роль, которой принадлежит блок."
TOOL001 tool Error Error Error "Отсутствует call_id" "Для связи инструмента необходим непустой строковый call_id." "Укажите один и тот же ID в вызове и результате."
TOOL002 tool Error Error Error "Повтор call_id" "Несколько вызовов имеют одинаковый ID в одном примере." "Различите вызовы и проверьте ссылки."
TOOL003 tool Error Error Error "Имя инструмента" "У вызова нет непустого строкового имени." "Проверьте поле name."
TOOL004 tool Error Error Error "Некорректные аргументы" "Поле arguments отсутствует либо содержит синтаксически некорректный JSON." "Проверьте JSON аргументов."
TOOL005 tool Error Error Error "Некорректная схема" "Поле schema не соответствует метасхеме JSON Schema Draft 2020-12." "Проверьте типы и ограничения описания инструмента."
TOOL006 tool Warning Warning Error "Нет результата" "Для вызова не найден Tool Result с тем же call_id." "Проверьте полноту записи вызова."
TOOL007 tool Error Error Error "Нет вызова" "В примере нет Tool Call с указанным call_id." "Сверьте ссылку результата."
TOOL008 tool Error Error Error "Несколько результатов" "Для одного вызова указан более чем один результат." "Проверьте повтор и назначение результатов."
TOOL009 tool Error Error Error "Нарушен порядок" "Результат записан раньше соответствующего вызова." "Проверьте порядок блоков."
TOOL010 tool Info Info Warning "Роль инструмента" "Tool Call обычно находится в Assistant, Tool Result в Tool." "Проверьте роли в целевой схеме."
TOOL011 tool Off Off Warning "Незавершённое действие" "Новый запрос или следующий ответ начался при незавершённых вызовах." "Проверьте последовательность действий и результатов."
TOOL012 tool Off Off Info "Нет вызовов" "В основной части агентного примера отсутствуют вызовы." "Проверьте соответствие профилю Agentic SFT."
TOOL013 tool Info Info Warning "Аргументы вне объекта" "Значение arguments является JSON, но его тип отличается от объекта." "Уточните ожидаемый тип аргументов."
TOOL014 tool Error Error Error "Нет output" "У результата отсутствует обязательное поле output." "Проверьте содержимое результата."
PRV001 provenance Info Warning Info "Происхождение отсутствует" "Для Thinking не задано provenance. Источник неизвестен." "Проверьте наличие сведений о происхождении."
PRV002 provenance Warning Warning Warning "Неизвестный источник" "Строка origin не распознана. Значение сохранено без преобразования." "Уточните обозначение источника."
PRV003 provenance Error Error Error "Некорректный источник" "Объект provenance или его origin имеет неверный тип или пустое значение." "Проверьте структуру происхождения."
PRV004 provenance Error Error Error "Провайдер генерации" "Для synthetic требуется непустая строка provider." "Сверьте данные с журналом генерации."
PRV005 provenance Error Error Error "Модель генерации" "Для synthetic требуется непустой model_id." "Уточните идентификатор модели."
PRV006 provenance Error Error Error "Источник генерации" "Для synthetic требуется непустой source_example_id." "Проверьте идентификатор исходного примера."
PRV007 provenance Error Error Error "Дата генерации" "Для synthetic необходима корректная метка generated_at в RFC 3339." "Проверьте дату, время и смещение."
PRV008 provenance Error Error Error "Параметры генерации" "Для synthetic требуется объект parameters." "Проверьте исходные параметры."
PRV009 provenance Error Error Error "Статус проверки" "Для synthetic допустимы только pending, approved и rejected." "Сверьте статус с результатом проверки."
PRV010 provenance Info Warning Info "Ожидает проверки" "У синтетического блока установлен статус pending." "Проверьте блок вручную."
PRV011 provenance Warning Warning Warning "Отклонённый блок" "У синтетического блока установлен статус rejected." "Проверьте причину отклонения."
PRV012 provenance Off Warning Off "Не указан канал" "Поле channel отсутствует или пусто." "Уточните назначение канала Thinking."
PRV013 provenance Info Warning Info "Несогласованные поля" "Ручной блок содержит поля генерации либо исходный блок содержит статус синтетической проверки." "Проверьте origin и дополнительные сведения."
PRV014 provenance Off Info Off "Пустые параметры" "У синтетического блока объект parameters пуст." "Уточните, были ли заданы параметры."
SET001 dataset Warning Warning Warning "Точный дубликат" "Нормализованное содержимое полностью совпадает с другим примером области проверки." "Сравните JSON и метаданные совпавших записей."
SET002 dataset Warning Warning Warning "Длинный пример" "Суммарная длина текстовых блоков превышает порог примера." "Сверьте объём с ограничениями целевого формата."
SET003 dataset Warning Warning Warning "Пустой корпус" "В корпусе нет примеров." "Проверьте выбранный корпус."
SET004 dataset Error Error Error "Неверный счётчик" "Сохранённое количество примеров расходится с фактическим." "Проверьте целостность хранилища."
}

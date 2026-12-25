import {
  Shield,
  UserRound,
  Bot,
  BrainCircuit,
  BookOpenText,
  AlignLeft,
  Wrench,
  SquareTerminal,
  Box,
  MessageSquareText,
  type LucideIcon,
} from "lucide-react";
import { kind, type Block, type Type } from "./model";
export const types: Record<Type, { label: string; icon: LucideIcon; description: string }> = {
  system: { label: "System", icon: Shield, description: "Системная инструкция" },
  user: { label: "User", icon: UserRound, description: "Сообщение пользователя" },
  assistant: { label: "Assistant", icon: Bot, description: "Ответ ассистента" },
  thinking: { label: "Thinking", icon: BrainCircuit, description: "Ход рассуждений" },
  context: { label: "Context", icon: BookOpenText, description: "Дополнительный контекст" },
  summary: { label: "Summary", icon: AlignLeft, description: "Краткая сводка" },
  tool_call: { label: "Tool Call", icon: Wrench, description: "Вызов инструмента" },
  tool_result: { label: "Tool Result", icon: SquareTerminal, description: "Результат вызова" },
  opaque: { label: "Opaque", icon: Box, description: "Неизвестный блок" },
  text: { label: "Text", icon: MessageSquareText, description: "Текст сообщения" },
};
export const roles: Record<string, string> = {
  system: "System",
  user: "User",
  assistant: "Assistant",
  tool: "Tool",
};
export function roleLabel(value: string | null) {
  return value === null ? "Без роли" : Object.hasOwn(roles, value) ? roles[value] : value;
}
export function snippet(b: Block) {
  switch (kind(b)) {
    case "opaque":
      return b.kind + " · v" + String(b.version);
    case "tool_call":
      return b.data.name || b.data.call_id;
    case "tool_result":
      return b.data.call_id;
    default:
      return b.data.text?.slice(0, 100).trim() || "Пустой блок";
  }
}

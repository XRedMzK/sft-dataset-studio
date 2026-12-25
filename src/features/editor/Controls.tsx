import type { ButtonHTMLAttributes } from "react";
import { AlertDialog, Button, DropdownMenu } from "@radix-ui/themes";
import { ArrowDown, ArrowUp, ChevronDown, Copy, Ellipsis, Plus, Trash2 } from "lucide-react";
import { choices, type Choice, type Type } from "./model";
import { types } from "./catalog";

export function IconButton({
  label,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return <button type="button" className="icon-btn" title={label} aria-label={label} {...props} />;
}
export function Glyph({ type }: { type: Type }) {
  const Icon = types[type].icon;
  return (
    <span aria-hidden className="glyph" data-type={type}>
      <Icon />
    </span>
  );
}

export function ChoiceGrid({ onAdd }: { onAdd: (c: Choice) => void }) {
  return (
    <div className="choice-grid">
      {choices.map((c) => (
        <button key={c} aria-label={"Добавить " + types[c].label} onClick={() => onAdd(c)}>
          <Glyph type={c} />
          <span>
            <b>{types[c].label}</b>
            <small>{types[c].description}</small>
          </span>
        </button>
      ))}
    </div>
  );
}

export function AddMenu({
  onAdd,
  open,
  onOpen,
  compact = false,
}: {
  onAdd: (type: Choice) => void;
  open?: boolean;
  onOpen?: (open: boolean) => void;
  compact?: boolean;
}) {
  return (
    <DropdownMenu.Root open={open} onOpenChange={onOpen} modal={false}>
      <DropdownMenu.Trigger>
        <button className={compact ? "small-add" : "primary add-menu"} aria-label="Добавить блок">
          <Plus />
          Добавить блок
          <ChevronDown />
        </button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Content
        className="block-options"
        onKeyDown={(e) => {
          const choice = choices[Number(e.key) - 1];
          if (choice) {
            e.preventDefault();
            e.currentTarget
              .querySelectorAll<HTMLElement>('[role="menuitem"]')
              [Number(e.key) - 1]?.click();
          }
        }}
        sideOffset={6}
        align="start"
        onCloseAutoFocus={(e) => e.preventDefault()}
      >
        {choices.map((type, i) => (
          <DropdownMenu.Item key={type} onSelect={() => onAdd(type)}>
            <Glyph type={type} />
            {types[type].label}
            <small>{i + 1}</small>
          </DropdownMenu.Item>
        ))}
      </DropdownMenu.Content>
    </DropdownMenu.Root>
  );
}

export type Action = "duplicate" | "delete" | "up" | "down";
export function RowMenu({ turn, onAction }: { turn: boolean; onAction: (a: Action) => void }) {
  return (
    <DropdownMenu.Root modal={false}>
      <DropdownMenu.Trigger>
        <button
          className="icon-btn row-menu"
          aria-label={turn ? "Действия с ходом" : "Действия с блоком"}
        >
          <Ellipsis />
        </button>
      </DropdownMenu.Trigger>
      <DropdownMenu.Content align="end" onCloseAutoFocus={(e) => e.preventDefault()}>
        <DropdownMenu.Item onSelect={() => onAction("up")}>
          <ArrowUp size={15} />
          Выше
        </DropdownMenu.Item>
        <DropdownMenu.Item onSelect={() => onAction("down")}>
          <ArrowDown size={15} />
          Ниже
        </DropdownMenu.Item>
        <DropdownMenu.Item onSelect={() => onAction("duplicate")}>
          <Copy size={15} />
          Дублировать
        </DropdownMenu.Item>
        <DropdownMenu.Separator />
        <DropdownMenu.Item color="red" onSelect={() => onAction("delete")}>
          <Trash2 size={15} />
          Удалить
        </DropdownMenu.Item>
      </DropdownMenu.Content>
    </DropdownMenu.Root>
  );
}
export interface Question {
  title: string;
  description: string;
  action: string;
  confirm: () => void;
}
export function Confirm({ question, clear }: { question: Question; clear: () => void }) {
  return (
    <AlertDialog.Root
      open
      onOpenChange={(open) => {
        if (!open) clear();
      }}
    >
      <AlertDialog.Content maxWidth="395px">
        <AlertDialog.Title>{question.title}</AlertDialog.Title>
        <AlertDialog.Description color="gray" size="2">
          {question.description}
        </AlertDialog.Description>
        <div className="confirm-buttons">
          <AlertDialog.Cancel>
            <Button variant="soft" color="gray">
              Отмена
            </Button>
          </AlertDialog.Cancel>
          <AlertDialog.Action>
            <Button
              color="red"
              onClick={() => {
                clear();
                question.confirm();
              }}
            >
              {question.action}
            </Button>
          </AlertDialog.Action>
        </div>
      </AlertDialog.Content>
    </AlertDialog.Root>
  );
}

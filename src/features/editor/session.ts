import type { Backend, Snapshot } from "../../lib/editor";
import { errorMessage } from "../../lib/editor";
import { decode, encode, FieldError } from "./codec";
import type { Doc, Frame } from "./model";
import { change, type Edit } from "./operations";

export const DEBOUNCE = 650;
const HISTORY_LIMIT = 100;
type Phase = "saved" | "pending" | "saving" | "invalid" | "failed" | "conflict";
interface View extends Frame {
  phase: Phase;
  message?: string;
  target?: string;
  timestamp?: string;
}

// One session per open example. Frames share unchanged branches via Immer.
// Only one write may own the current revision, including during Ctrl+S/close.
export class Session {
  private view: View;
  private listeners = new Set<() => void>();
  private previous: Frame[] = [];
  private next: Frame[] = [];
  private group?: string;
  private lastEdit = 0;
  private persisted: Doc;
  private committedAt?: string;
  private revision: string;
  private timer?: ReturnType<typeof setTimeout>;
  private writing?: Promise<boolean>;

  constructor(
    snapshot: Snapshot,
    private backend: Backend,
  ) {
    const doc = decode(snapshot.json);
    const first = doc.turns[0];
    this.view = {
      doc,
      focus: first?.blocks[0]?.id ?? first?.id ?? null,
      phase: "saved",
      timestamp: doc.updated_at,
    };
    this.persisted = doc;
    this.committedAt = doc.updated_at;
    this.revision = snapshot.revision;
  }

  subscribe = (notify: () => void) => {
    this.listeners.add(notify);
    return () => {
      this.listeners.delete(notify);
    };
  };
  get = () => this.view;
  get dirty() {
    return this.persisted !== this.view.doc || !!this.writing;
  }
  get canUndo() {
    return this.previous.length > 0;
  }
  get canRedo() {
    return this.next.length > 0;
  }

  private patch(update: Partial<View>) {
    this.view = { ...this.view, ...update };
    for (const notify of this.listeners) notify();
  }
  private frame(): Frame {
    return { doc: this.view.doc, focus: this.view.focus };
  }

  select = (focus: string | null) => {
    this.group = undefined;
    this.patch({ focus });
  };
  edit = (op: Edit, group?: string) => {
    const current = this.frame();
    const next = change(current, op);
    if (next.doc === current.doc) return;
    const now = Date.now();
    if (!group || group !== this.group || now - this.lastEdit > 750) {
      this.previous.push(current);
      if (this.previous.length > HISTORY_LIMIT) this.previous.shift();
    }
    this.lastEdit = now;
    this.group = group;
    this.next = [];
    this.apply(next);
  };
  undo = () => this.travel(this.previous, this.next);
  redo = () => this.travel(this.next, this.previous);
  private travel(from: Frame[], to: Frame[]) {
    const dest = from.pop();
    if (!dest) return;
    this.group = undefined;
    to.push(this.frame());
    this.apply(dest);
  }

  private apply(frame: Frame) {
    clearTimeout(this.timer);
    const clean = this.persisted === frame.doc && !this.writing;
    const timestamp = clean ? this.committedAt : new Date().toISOString();
    if (this.view.phase === "conflict" && !clean) {
      this.patch({ ...frame, timestamp });
      return;
    }
    this.patch({
      ...frame,
      timestamp,
      phase: clean ? "saved" : "pending",
      message: undefined,
      target: undefined,
    });
    if (!clean) this.schedule();
  }

  private schedule() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      void this.save();
    }, DEBOUNCE);
  }
  dispose() {
    clearTimeout(this.timer);
  }

  serialize(formatted = false) {
    return encode(this.view.doc, formatted, this.view.timestamp);
  }
  private async save(): Promise<boolean> {
    if (this.writing) return this.writing;
    if (this.view.phase === "conflict") return false;
    if (!this.dirty) return true;
    const doc = this.view.doc;
    let json: string;
    try {
      json = this.serialize();
    } catch (error) {
      this.patch({
        phase: "invalid",
        message: error instanceof FieldError ? error.message : "Ошибка сериализации",
        target: error instanceof FieldError ? error.target : undefined,
      });
      return false;
    }
    this.patch({ phase: "saving", message: undefined, target: undefined });
    this.writing = Promise.resolve()
      .then(() => this.backend.save(json, this.revision))
      .then((stamp) => {
        this.revision = stamp.revision;
        this.persisted = doc;
        this.committedAt = stamp.updatedAt;
        if (doc === this.view.doc) {
          clearTimeout(this.timer);
          this.patch({ phase: "saved", timestamp: stamp.updatedAt });
        } else {
          this.patch({ phase: "pending" });
          this.schedule();
        }
        return true;
      })
      .catch((error: unknown) => {
        clearTimeout(this.timer);
        this.patch({
          phase: error === "conflict" ? "conflict" : "failed",
          message: errorMessage(error),
        });
        return false;
      })
      .finally(() => {
        this.writing = undefined;
      });
    return this.writing;
  }

  flush = async (): Promise<boolean> => {
    this.group = undefined;
    while (this.dirty) {
      clearTimeout(this.timer);
      if (!(await this.save())) return false;
    }
    return true;
  };
}

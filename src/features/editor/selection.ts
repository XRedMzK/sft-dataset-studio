import type { Block, Doc, DocIndex, Position, Turn } from "./model";
import type { Session } from "./session";
export interface Selection {
  session: Session;
  doc: Doc;
  index: DocIndex;
  at?: Position;
  turn?: Turn;
  block?: Block;
  show: (id: string | null) => void;
}
export function updates({ session, at, block }: Selection) {
  function editBlock(edit: (b: Block) => void, key?: string) {
    if (!at || !block) return;
    session.edit(
      ({ doc }) => edit(doc.turns[at.turn]!.blocks[at.block]!),
      key ? block.id + ":" + key : undefined,
    );
  }
  function editTurn(edit: (t: Turn) => void, key?: string) {
    if (!at) return;
    session.edit(({ doc }) => edit(doc.turns[at.turn]!), key);
  }
  return { editBlock, editTurn };
}

// @vitest-environment jsdom
import { fireEvent, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { textBlock } from "./editor.fixture";
import { code, setup } from "./ui.fixture";

const count = 4096;
const now = () => performance.now();

it.each([1, 1024])(
  "renders and edits 4096 blocks distributed over %i turns",
  async (turnCount) => {
    const size = count / turnCount;
    const turns = Array.from({ length: turnCount }, (_, i) => ({
      id: "t" + i,
      scope: "main",
      role: "assistant",
      blocks: Array.from({ length: size }, (_, j) => textBlock("b" + (i * size + j))),
    }));
    const json = JSON.stringify({
      id: "e",
      dataset_id: "d",
      record: "example",
      schema_version: 1,
      turns,
    });
    const start = now();
    const { data, save } = await setup(json);
    const mounted = now();
    const outline = screen.getByTestId("outline");
    const rendered = () => outline.querySelectorAll("[data-node]").length;
    const initial = rendered();
    expect(initial).toBeLessThan(35);
    expect(screen.getByLabelText("Ответ ассистента")).toHaveValue("[b0]");
    const begin = now();
    fireEvent.scroll(outline, { target: { scrollTop: (count + turnCount) * 54 - 640 } });
    fireEvent.click(screen.getByLabelText("Ход " + turnCount + " · Assistant · " + size));
    const navigated = now();
    const input = screen.getByLabelText("Ответ ассистента");
    expect(input).toHaveValue("[b4095]");
    const startEdit = now();
    fireEvent.change(input, { target: { value: "[edit]" } });
    const edited = now();
    fireEvent.click(screen.getByLabelText("Переместить выше"));
    fireEvent.click(screen.getByLabelText("Сохранить сейчас"));
    await screen.findByText("Сохранено");
    const saved = now();
    expect(save).toHaveBeenCalledTimes(1);
    const updated = JSON.parse(data.get("e")!.json).turns;
    expect(updated.at(-1).blocks.at(-2)).toMatchObject({ id: "b4095", data: { text: "[edit]" } });
    expect(updated.at(-1).blocks.at(-1).id).toBe("b4094");
    expect(rendered()).toBeLessThan(35);
    const startPreview = now();
    fireEvent.click(screen.getByLabelText("JSON Preview"));
    const preview = await code("JSON примера");
    const done = now();
    const complete = JSON.parse(preview.state.doc.toString());
    expect(complete.turns).toEqual(updated);
    expect(complete.turns.flatMap((t: { blocks: unknown[] }) => t.blocks)).toHaveLength(count);
    console.info(
      "4096 blocks · jsdom · " +
        turnCount +
        " turns · rows " +
        initial +
        "/" +
        rendered() +
        " · ms mount/nav/edit/move+mock save/preview " +
        [
          mounted - start,
          navigated - begin,
          edited - startEdit,
          saved - edited,
          done - startPreview,
        ]
          .map(Math.round)
          .join("/"),
    );
  },
  15000,
);

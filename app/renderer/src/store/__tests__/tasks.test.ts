import "extensions";
import undoableTasks, {
  addTaskCard,
  addTaskList,
  removeTaskList,
  setTaskCardDone,
  setTaskCardNotDone,
  setTaskListPriority,
  skipTaskCard,
} from "store/tasks";
import type { TaskList } from "store/tasks";
import type { AnyAction } from "@reduxjs/toolkit";

type State = ReturnType<typeof undoableTasks>;

const run = (actions: AnyAction[], start?: State): State =>
  actions.reduce(
    (state, action) => undoableTasks(state, action),
    start ?? undoableTasks(undefined, { type: "@@init" })
  );

const lists = (s: State): TaskList[] => s.present;

describe("tasks reducer", () => {
  it("makes the first list the priority list", () => {
    const s = run([addTaskList(" work "), addTaskList("home")]);
    expect(lists(s).map((l) => [l.title, l.priority])).toEqual([
      ["WORK", true],
      ["HOME", false],
    ]);
  });

  it("adds cards and marks them done and not done", () => {
    let s = run([addTaskList("work")]);
    const listId = lists(s)[0]._id;
    s = run([addTaskCard({ listId, cardText: "write tests" })], s);
    const cardId = lists(s)[0].cards[0]._id;
    expect(lists(s)[0].cards[0].text).toBe("Write tests");

    s = run([setTaskCardDone({ listId, cardId })], s);
    expect(lists(s)[0].cards[0].done).toBe(true);

    s = run([setTaskCardNotDone({ listId, cardId })], s);
    expect(lists(s)[0].cards[0].done).toBe(false);
  });

  it("moves the first open card behind the other open cards on skip", () => {
    let s = run([addTaskList("work")]);
    const listId = lists(s)[0]._id;
    s = run(
      ["a", "b", "c"].map((cardText) =>
        addTaskCard({ listId, cardText })
      ),
      s
    );
    s = run([skipTaskCard(listId)], s);
    expect(lists(s)[0].cards.map((c) => c.text)).toEqual([
      "B",
      "C",
      "A",
    ]);
  });

  it("switches the priority list", () => {
    let s = run([addTaskList("a"), addTaskList("b")]);
    const second = lists(s)[1]._id;
    s = run([setTaskListPriority(second)], s);
    expect(lists(s).map((l) => l.priority)).toEqual([false, true]);
  });

  it("caps undo history at 50 steps", () => {
    let s = run([addTaskList("seed")]);
    for (let i = 0; i < 60; i++) {
      s = run(
        [addTaskList(`l${i}`), removeTaskList(lists(s).at(-1)!._id)],
        s
      );
    }
    expect(s.past.length).toBeLessThanOrEqual(50);
  });
});

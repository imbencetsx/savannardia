import { attach, detach, detached, event, send as sendTo } from "ardia/cdp";

const WORLD = "savannah";
const PATIENCE = 5000;

type CdpEvent = { session: number; method: string; params?: any; sessionId?: string };
export type Frame = { evaluate<T>(expression: string): Promise<T> };
export type Page = {
  send(method: string, params?: Record<string, unknown>): Promise<any>;
  /** The page's own frames; `everywhere` adds those of other sites inside it. */
  frames(everywhere: boolean): Promise<Frame[]>;
  onGone(listener: () => void): void;
  close(): void;
};

/** A dialog on the page can hold an answer back for ever. */
function inTime<T>(answer: Promise<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("the page didn't answer")), PATIENCE);
    answer.then(resolve, reject).finally(() => clearTimeout(timer));
  });
}

/** A tab's page over DevTools. What runs in it runs in a world of its own that the page can't see. */
export async function openPage(tab: string): Promise<Page> {
  const { session } = await attach(tab);
  const inside: string[] = [];
  const gone: (() => void)[] = [];
  const offs = [
    event.on((happened: CdpEvent) => {
      if (happened.session !== session) return;
      if (happened.method === "Target.attachedToTarget" && happened.params.targetInfo.type === "iframe") {
        inside.push(happened.params.sessionId);
      }
    }),
    detached.on((ended: { session: number }) => {
      if (ended.session === session) gone.forEach((listener) => listener());
    }),
  ];
  const send = async (method: string, params: Record<string, unknown> = {}, target?: string): Promise<any> => {
    const answer = await inTime<any>(target ? sendTo(session, method, params, target) : sendTo(session, method, params));
    if (answer.error) throw new Error(`${method}: ${answer.error.message}`);
    return answer.result;
  };

  const framesOf = async (target?: string): Promise<Frame[]> => {
    const { frameTree } = await send("Page.getFrameTree", {}, target);
    const ids: string[] = [];
    const walk = (tree: any) => {
      ids.push(tree.frame.id);
      (tree.childFrames ?? []).forEach(walk);
    };
    walk(frameTree);
    const frames = await Promise.all(
      ids.map(async (frameId): Promise<Frame[]> => {
        try {
          const { executionContextId } = await send("Page.createIsolatedWorld", { frameId, worldName: WORLD }, target);
          const evaluate = async (expression: string) => {
            const answer = await send(
              "Runtime.evaluate",
              { expression, contextId: executionContextId, returnByValue: true },
              target,
            );
            if (answer.exceptionDetails) throw new Error(answer.exceptionDetails.text);
            return answer.result.value;
          };
          return [{ evaluate }];
        } catch {
          return []; // The frame went away meanwhile.
        }
      }),
    );
    return frames.flat();
  };

  return {
    send,
    async frames(everywhere) {
      const frames = await framesOf();
      if (!everywhere) return frames;
      inside.length = 0;
      const look = { autoAttach: true, waitForDebuggerOnStart: false, flatten: true };
      await send("Target.setAutoAttach", look);
      await new Promise((resolve) => setTimeout(resolve, 50));
      for (let next = 0; next < inside.length; next++) {
        try {
          await send("Target.setAutoAttach", look, inside[next]);
          frames.push(...(await framesOf(inside[next])));
        } catch {} // It went away meanwhile.
      }
      return frames;
    },
    onGone: (listener) => void gone.push(listener),
    close() {
      offs.forEach((off) => off());
      detach(session).catch(() => {});
    },
  };
}

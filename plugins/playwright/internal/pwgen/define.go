package pwgen

// defineBody は define.ts の、頭の行の後ろ（PLAYWRIGHT_REQ19）。どの N でも同じ。
const defineBody = `import * as $pw from "@playwright/test";
import * as $rt from "@hozo/runtime";

export interface Step {
  readonly expect: readonly string[];
  update(name: string, value: string): void;
}

export interface Player {
  readonly actor: string;
  readonly params: object;
}

export interface App<T, C> {
  readonly name: string;
  readonly connects: boolean;
  connect(browser: $pw.Browser, target: T): Promise<C>;
  close(connection: C): Promise<void>;
  run(usecase: string, connection: C, actor: Player, step: Step, args: readonly unknown[]): Promise<unknown>;
}

export function defineApp<T, C>(app: {
  readonly name: string;
  readonly connects: boolean;
  connect(browser: $pw.Browser, target: T): Promise<C>;
  close(connection: C): Promise<void>;
  readonly usecases: Readonly<Record<string, (connection: C, actor: Player, step: Step, ...args: never[]) => Promise<unknown>>>;
}): App<T, C> {
  return {
    name: app.name,
    connects: app.connects,
    connect: (browser, target) => app.connect(browser, target),
    close: (connection) => app.close(connection),
    run(usecase, connection, actor, step, args) {
      const body = app.usecases[usecase] as ((connection: C, actor: Player, step: Step, ...args: readonly unknown[]) => Promise<unknown>) | undefined;
      if (body === undefined) {
        throw new Error(` + "`" + `app ${app.name} has no usecase ${usecase}` + "`" + `);
      }
      return body(connection, actor, step, ...args);
    },
  };
}

export interface Usecase<K extends string, R> {
  readonly name: string;
  readonly app: App<unknown, unknown>;
  readonly with: Readonly<Record<string, unknown>> | undefined;
  readonly args: readonly unknown[];
  readonly actors?: (actor: K) => void;
  readonly returns?: () => R;
}

export function defineUsecase<K extends string, R>(app: App<unknown, unknown>, name: string, args: readonly unknown[], add: Readonly<Record<string, unknown>> | undefined): Usecase<K, R> {
  return { name, app, with: add, args };
}

export interface Actor<K extends string, P> {
  readonly actor: K;
  readonly params: P;
  does<R>(usecase: Usecase<K, R>, options?: { readonly expect?: readonly string[] }): Promise<R>;
}

export async function defineActor<K extends string, P>(
  browser: $pw.Browser,
  actor: K,
  params: P,
  codec: $rt.Codec<P> | undefined,
  apps: readonly App<unknown, unknown>[],
  targets: Readonly<Record<string, unknown>>,
  use: (actor: Actor<K, P>) => Promise<void>,
): Promise<void> {
  const connections = new Map<string, unknown>();
  try {
    for (const app of apps) {
      const target = targets[app.name];
      if (app.connects && target === undefined) {
        throw new Error(` + "`" + `use.apps.${app.name} is not set: ${actor} uses the app ${app.name}` + "`" + `);
      }
      connections.set(app.name, await app.connect(browser, target));
    }
    let current = params;
    await use({
      actor,
      get params() {
        return current;
      },
      does<R>(usecase: Usecase<K, R>, options?: { readonly expect?: readonly string[] }): Promise<R> {
        return $pw.test.step(usecase.name, async () => {
          if (!connections.has(usecase.app.name)) {
            throw new Error(` + "`" + `${actor} does not use the app ${usecase.app.name}` + "`" + `);
          }
          const step: Step = {
            expect: options?.expect ?? [],
            update(name, value) {
              current = $merge(actor, codec, current, { [name]: value });
            },
          };
          const player = { actor, params: usecase.with === undefined ? current : $merge(actor, codec, current, usecase.with) } as Player;
          return (await usecase.app.run(usecase.name, connections.get(usecase.app.name), player, step, usecase.args)) as R;
        });
      },
    });
  } finally {
    for (const app of apps) {
      if (connections.has(app.name)) {
        await app.close(connections.get(app.name));
      }
    }
  }
}

function $merge<P>(actor: string, codec: $rt.Codec<P> | undefined, params: P, add: Readonly<Record<string, unknown>>): P {
  if (codec === undefined) {
    throw new Error(` + "`" + `${actor} has no @e2e.example params to replace` + "`" + `);
  }
  return $rt.json.parse(codec, JSON.stringify({ ...(JSON.parse(codec.write(params)) as object), ...add }));
}
`

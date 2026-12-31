/// <reference path="./decorators.d.ts" />
/// <reference path="./models.d.ts" />
/// <reference path="./ui.d.ts" />

declare module "harness" {
  export type EventName =
    | "login"
    | "joined"
    | "command"
    | "resolve"
    | "switch"
    | "switched"
    | "tick"
    | "transfer_ready"
    | "transfer_cancelled"
    | "delivered"
    | "disconnect"
    | "menu_click"
    | "menu_close"
    | "form_submit"
    | "form_cancel"
    | "pack_status"
    | "broadcast_receipt"
    | "timer"
    | "service"
    | "service_reply"
    | "permissions_changed"
    | "display_click"
    | "world_result"
    | "http_result"
    | "chat"
    | "command_input"
    | "kick"
    | "transfer_failed"
    | "server_changed"
    | "channel"
    | "presence"
    | "server_timer"
    | "web_request"
    | "web_result"
    | "web_page"
    | "command_denied";

  export type Capability =
    | "events"
    | "storage"
    | "messages"
    | "routing"
    | "groups"
    | "cancel"
    | "ui"
    | "network"
    | "timers"
    | "services"
    | "loom"
    | "http"
    | "presence"
    | "web";

  export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

  export interface Event {
    readonly version: 1;
    readonly event: EventName;
    readonly now: number;
    readonly event_id: string;
    readonly session: string;
    readonly player: string;
    readonly name: string;
    readonly locale: string | null;
    readonly lang: Record<string, string>;
    readonly server: string;
    readonly argument: string;
    readonly path: readonly string[];
    readonly arguments: Record<string, string | number | boolean | string[]> | null;
    readonly permissions: readonly string[];
    readonly targets: readonly { server: string; slots: number }[];
    readonly state: Json;
    readonly store?: Record<string, { value: Json; expires?: number }>;
    readonly config?: Record<string, Json>;
    readonly network?: Directory;
    readonly interaction?: Interaction;
  }

  export type Scope = "player" | "server" | "network";
  export type Mutation = { scope: Scope; key: string } & (
    | { type: "set"; value: Json; ttl?: number }
    | { type: "delete" }
    | { type: "increment"; delta: number; min?: number; max?: number }
    | { type: "check"; expected: Json }
  );

  export interface Output {
    mutations?: Mutation[];
    result?: number;
    state?: Json;
    notice?: Text;
    tone?: Tone;
    messages?: Text[];
    deny?: string;
    route?: string;
    suggestions?: Record<string, string[]>;
    tooltips?: Record<string, Text>;
    players?: Record<string, string>;
    party?: string[];
    deliveries?: { id: string; message: Text }[];
    transfer?: { id: string; server: string; committed: boolean };
    effects?: Effect[];
    broadcasts?: { audience: Audience; effect: BroadcastEffect; receipt?: string }[];
  }

  export type Operation =
    | { type: "snapshot" | "nearby" | "inventory" | "block" }
    | { type: "teleport"; dimension: string; position: [number, number, number] };

  export type Tone = "info" | "success" | "warning" | "error" | "progress";
  export type Placeholders = Record<string, string | number | boolean>;
  export interface Feedback {
    publish(topic: string, data: Json, recipient?: string): void;
    http(id: string, endpoint: string, body?: Json): void;
    world(id: string, operation: Operation): void;
    respond(value: WebResponse): void;
    notice(text: Text): void;
    lang(key: string, values?: Placeholders): Text;
    notify(level: Tone, key: string, values?: Placeholders): void;
    message(text: Text): void;
    route(server: string): void;
    deny(reason: string): void;
    state(value: Json): void;
    get(scope: Scope, key: string): Json | undefined;
    transaction(...mutations: Mutation[]): void;
    effect(value: Effect): void;
    display(display: Display): void;
    hideDisplay(id: string): void;
    sidebar(title: Text, lines: Text[]): void;
    clearSidebar(): void;
    schedule(id: string, delayMs: number, data?: Json, repeatMs?: number): void;
    cancelTimer(id: string): void;
    call(service: string, version: number, method: string, data: Json, id: string): void;
    reply(data: Json): void;
    broadcast(audience: Audience, effect: BroadcastEffect, receipt?: string): void;
    map(image: Extract<Effect, { type: "map" }>["image"]): void;
    pack(pack: Extract<Effect, { type: "pack" }>["pack"]): void;
    removePack(id: string): void;
    menu(menu: Menu): void;
    form(form: Form): void;
    cancelForm(): void;
    close(): void;
    chat(text: Text): void;
    actionBar(text: Text): void;
    title(title: Text, subtitle?: Text, timing?: Timing): void;
    tab(header: Text, footer: Text): void;
    sound(name: string, options?: Sound): void;
    bossBar(id: string, title: Text, progress: number, options?: BarStyle): void;
    removeBossBar(id: string): void;
  }

  export type Handler = (
    event: Event,
    feedback: Feedback,
  ) => void | number | Output | Promise<void | number | Output>;

  export type Argument =
    | "bool"
    | "integer"
    | "long"
    | "float"
    | "double"
    | "word"
    | "string"
    | "greedy"
    | "uuid"
    | "player"
    | "players"
    | "server"
    | "mode"
    | "choice";

  export type Suggestion = string | { value: string; tooltip: Text };

  export interface Command {
    literal(name: string): Command;
    argument(
      name: string,
      type: Argument,
      options?: {
        min?: number;
        max?: number;
        values?: string[];
      },
    ): Command;
    requires(permission: string): this;
    describe(key: string): this;
    run(handler: (ctx: CommandCtx) => ReturnType<Handler>): this;
    executes(handler: Handler): this;
    suggests(callback: (event: Event) => Suggestion[] | Promise<Suggestion[]>): this;
    redirect(target: string): this;
    fork(target: string): this;
  }

  export type WebApp = { root?: string } & (
    | { framework: "vite" | "static"; output?: string; spa?: boolean }
    | { framework: "next" }
    | { framework: "custom"; entry: string; output?: string; spa?: boolean }
  );

  export interface Addon {
    /** Served when the operator assigns this addon a port in [web.apps]. */
    web?: WebApp;
    pages?: {id: string; title: string; permission?: string}[];
    name?: string;
    version?: 1;
    capabilities?: Capability[];
    lang?: Record<string, Record<string, string>>;
    settings?: {
      version: number;
      defaults: Record<string, Json>;
      migrations?: Record<number, Record<string, string>>;
      env?: Record<string, string>;
    };
    subscriptions?: string[];
    jobs?: ({ id: string; server?: string; distributed?: boolean } & (
      | { cron: string }
      | { every_seconds: number }
    ))[];
    provides?: Record<string, number>;
    serviceConsumers?: Record<string, string[]>;
    requires?: Record<string, number>;
    dependencies?: { required?: string[]; optional?: string[] };
    setup?: (api: typeof harness) => void | Promise<void>;
    commands?: Record<string, Handler>;
    events?: Partial<Record<EventName, Handler>>;
    handle?: Handler;
  }

  export function defineAddon(options: Addon): Addon;
  export function command(name: string): Command;
  export function on(name: EventName, handler: Handler): void;
  export function mm(text: string, placeholders?: Record<string, string>): Text;
  export function lang(event: Event, key: string, values?: Placeholders): Text;
  export function registerLang(locale: string, entries: Record<string, string>): void;
  export const harness: {
    command: typeof command;
    on: typeof on;
    defineAddon: typeof defineAddon;
    mm: typeof mm;
    lang: typeof lang;
    registerLang: typeof registerLang;
    Command: typeof Command;
    Arg: typeof Arg;
    Run: typeof Run;
    Listener: typeof Listener;
    EventHandler: typeof EventHandler;
    Addon: typeof Addon;
    Events: typeof Events;
    adventure: typeof adventure;
    item: typeof item;
    Model: typeof Model;
    Id: typeof Id;
    Field: typeof Field;
    Index: typeof Index;
    Unique: typeof Unique;
    Ref: typeof Ref;
    ref: typeof ref;
  };
}

declare const harness: typeof import("harness").harness;

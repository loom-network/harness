declare module "harness" {
  export interface CommandOptions {
    permission?: string;
    description?: string;
    aliases?: string[];
  }

  export interface ArgOptions {
    type?: Argument | "int";
    min?: number;
    max?: number;
    values?: string[];
    optional?: boolean;
    greedy?: boolean;
    suggest?(partial: string, ctx: SuggestionCtx): Suggestion[] | Promise<Suggestion[]>;
  }

  export function Command(path: string, options?: CommandOptions): ClassDecorator;
  export function Arg(name: string, options?: ArgOptions): PropertyDecorator;
  export function Run(target: object, method: string | symbol): void;
  export function Listener(target: new () => object): void;
  export function EventHandler(event: EventName, argument?: string): MethodDecorator;
  export function Addon(options: Addon): ClassDecorator;

  export const Events: {
    readonly Login: "login";
    readonly Joined: "joined";
    readonly Command: "command";
    readonly Resolve: "resolve";
    readonly Switch: "switch";
    readonly Switched: "switched";
    readonly Tick: "tick";
    readonly TransferReady: "transfer_ready";
    readonly TransferCancelled: "transfer_cancelled";
    readonly Delivered: "delivered";
    readonly Disconnect: "disconnect";
    readonly MenuClick: "menu_click";
    readonly MenuClose: "menu_close";
    readonly FormSubmit: "form_submit";
    readonly FormCancel: "form_cancel";
    readonly PackStatus: "pack_status";
    readonly BroadcastReceipt: "broadcast_receipt";
    readonly Timer: "timer";
    readonly Service: "service";
    readonly ServiceReply: "service_reply";
    readonly PermissionsChanged: "permissions_changed";
    readonly DisplayClick: "display_click";
    readonly WorldResult: "world_result";
    readonly HttpResult: "http_result";
    readonly Chat: "chat";
    readonly CommandInput: "command_input";
    readonly Kick: "kick";
    readonly TransferFailed: "transfer_failed";
    readonly ServerChanged: "server_changed";
    readonly Channel: "channel";
    readonly Presence: "presence";
    readonly ServerTimer: "server_timer";
    readonly WebRequest: "web_request";
    readonly WebPage: "web_page";
    readonly WebResult: "web_result";
    readonly CommandDenied: "command_denied";
  };

  export type Player = Pick<Directory["players"][number], "id"> &
    Partial<Directory["players"][number]>;

  export interface Sender {
    readonly id: string;
    readonly name: string;
    readonly server: string;
    readonly locale: string | null;
    hasPermission(name: string): boolean;
    sendMessage(text: Text): void;
    actionBar(text: Text): void;
    title(title: Text, subtitle?: Text, timing?: Timing): void;
    playSound(name: string, options?: Sound): void;
    transfer(server: string): void;
  }

  export interface Store {
    keys(prefix?: string): string[];
    get<T extends Json>(key: string, fallback: T): T;
    get<T extends Json = Json>(key: string): T | undefined;
    set(key: string, value: Json, ttl?: number): void;
    delete(key: string): void;
    increment(key: string, delta?: number, bounds?: { min?: number; max?: number }): void;
    check(key: string, expected: Json): void;
  }

  export type SuggestionCtx = Omit<Event, "lang" | "store"> & {
    store(scope: Scope): Pick<Store, "get" | "keys">;
    db<T extends object>(
      type: new () => T,
    ): Pick<Repository<T>, "find" | "findOne" | "findById" | "findByIds" | "count">;
    readonly sender: Pick<Sender, "id" | "name" | "server" | "locale" | "hasPermission">;
    lang(key: string, values?: Placeholders): Text;
  };
  export type EventCtx<T = Json> = Omit<Event, "lang" | "arguments" | "store"> & {
    readonly args: T;
    readonly arguments: T;
    readonly sender: Sender;
    readonly ui: Feedback;
    readonly adventure: typeof adventure;
    lang(key: string, values?: Placeholders): Text;
    notify(level: Tone, key: string, values?: Placeholders): void;
    readonly strings: Readonly<Record<string, string>>;
    store(scope: Scope): Store;
    db<T extends object>(type: new () => T): Repository<T>;
    playerValue<T extends Json = Json>(id: string, key: string): T | undefined;
    gui(options: Pick<Menu, "id" | "title" | "rows">): Gui;
    http: {
      get(endpoint: string, id?: string): void;
      post(endpoint: string, body: Json, id?: string): void;
    };
    services: {
      call(service: string, version: number, method: string, data: Json, id?: string): void;
      reply(value: Json): void;
    };
    publish(topic: string, data: Json, recipient?: string): void;
  };
  export type WebCtx = EventCtx<WebRequest> & { event: "web_request" };
  export type WebTransfer = {
    traceId?: string;
    protocol?: number | null;
    time: number;
    kind: string;
    source: string;
    destination: string;
    success: boolean;
    elapsedMs: number;
  };
  export type CommandDenial = {
    time: number;
    command: string;
    permission: string;
    reason: string;
    server: string;
  };
  export type OperationVolume = { success: number; failure: number; buckets: number[] };
  export type RoutingFailureCount = { protocol: number; server: string; count: number };
  export type OperationCounters = {
    boot: string;
    boundsMs: number[];
    login: OperationVolume;
    transfer: OperationVolume;
    queue: number[];
    failures: RoutingFailureCount[];
  };
  export interface WebRequest {
    method: "GET" | "POST";
    path: string;
    body: Json;
    token: string | null;
    authenticated: boolean;
    preview: boolean;
    metrics?: {
      revision: number;
      lobby: string;
      draining: boolean;
      servers: Array<{
        id: string;
        ready: boolean;
        draining: boolean;
        players: number;
        capacity: number;
        reserved: number;
        tps: number;
        mspt: number;
        p95: number;
        workers: number;
        queue: number;
        overloaded: number;
      }>;
      players: Array<{ id: string; name: string; server: string; region: number; queue: number }>;
      addons: Array<{
        name: string;
        calls: number;
        failed: number;
        timeouts: number;
        avgUs: number;
        maxUs: number;
      }>;
      transfers: WebTransfer[];
      operations?: OperationCounters;
      statisticsScope?: string | null;
      services?: Record<string, number> | null;
      inspection?: {
        online: boolean;
        operator: boolean;
        server: string;
        permissions: string[];
        transfers: WebTransfer[];
        denials: CommandDenial[];
      };
    };
  }
  export type WebOperation =
    | { type: "server-list"; revision: number; settings: Json; apply?: boolean }
    | { type: "evacuate"; server: string; target: string; limit: number }
    | {
        type: "settings";
        name: string;
        revision: number;
        changes: Record<string, Json>;
        apply: boolean;
      }
    | { type: "rollback"; name: string; revision: number }
    | { type: "drain" | "reopen"; server: string }
    | { type: "restart-managed"; server: string; boot: string }
    | { type: "proxy-drain" | "proxy-reopen" | "reload" };
  export type WebRead =
    | { type: "server-list" }
    | { type: "service"; service: string; version: number; method: string; data: Json }
    | { type: "regions" | "maintenance"; server: string }
    | { type: "addons" | "pages" }
    | { type: "routing-traces" }
    | { type: "routing-trace"; id: string }
    | { type: "page"; addon: string; id: string };
  export type WebResponse =
    | {
        authenticate: {
          id: string;
          server: string;
          name?: string;
          history?: string;
          inspect?: { id: string; previous?: string };
        };
      }
    | {
        status?: number;
        body: Json;
        token?: string | null;
        expiresIn?: number;
        operation?: WebOperation;
        read?: WebRead;
      };

  export type CommandCtx<T = NonNullable<Event["arguments"]>> = EventCtx<T> & { event: "command" };
  export type MenuCtx = EventCtx & { event: "menu_click"; interaction: Interaction };
  export type HttpCtx = EventCtx<{ status: number; body: Json } | { error: string }>;
  export type ServiceCtx = EventCtx<{
    caller: string;
    call: { service: string; method: string; version: number; data: Json; id: string };
  }>;
  export type ChannelCtx = EventCtx<{ sender: string; payload: Json }>;

  export interface Gui {
    fill(value: Item): this;
    border(value: Item): this;
    slot(
      slot: number,
      value: Item,
      handler?: (ctx: MenuCtx) => void | Promise<void>,
      cooldownMs?: number,
    ): this;
    back(handler: (ctx: MenuCtx) => void | Promise<void>): this;
    open(): void;
  }

  export interface ItemBuilder {
    name(text: Text): this;
    lore(...lines: Text[]): this;
    count(count: number): this;
    glint(enabled?: boolean): this;
    build(): Item;
  }
  export function item(material: string): ItemBuilder;

  export const adventure: {
    miniMessage: typeof mm;
    format(parts: TemplateStringsArray, ...values: (string | number | boolean)[]): Text;
    text(text: string, color?: string): Text;
    join(...parts: Text[]): Text;
    hover(text: Text, hover: Text): Text;
    click(
      text: Text,
      action: "run_command" | "suggest_command" | "open_url" | "copy_to_clipboard" | "change_page",
      value: string,
    ): Text;
    translate(key: string, ...values: Text[]): Text;
    keybind(key: string): Text;
  };
}

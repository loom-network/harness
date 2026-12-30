declare module "harness" {
  export interface Directory {
    revision: number;
    lobby: string;
    locale: string | null;
    previous_server: string | null;
    settings: {
      view_distance: number;
      chat_mode: number;
      chat_colors: boolean;
      skin_parts: number;
      main_hand: number;
      text_filtering: boolean;
      server_listing: boolean;
    } | null;
    players: {
      id: string;
      name: string;
      server: string;
      session: string;
      locale: string | null;
      previous_server: string | null;
      skin: Item["head"] | null;
      region: number;
    }[];
    servers: Server[];
    groups: Record<string, string[]>;
    modes: Record<string, string>;
    aliases: Record<string, string>;
  }

  export interface Server {
    id: string;
    tags: string[];
    protocol: number;
    ready: boolean;
    draining: boolean;
    eligible: boolean;
    players: number;
    capacity: number;
    reserved: number;
    tps: number;
    mspt: number;
    p95: number;
    queue: number;
    overloaded_regions: number;
    spawns: string[];
  }

  export type Text =
    | string
    | { mini: string; placeholders?: Record<string, string> }
    | {
        text?: string;
        color?: string;
        bold?: boolean;
        italic?: boolean;
        underlined?: boolean;
        strikethrough?: boolean;
        obfuscated?: boolean;
        font?: string;
        translate?: string;
        keybind?: string;
        with?: Text[];
        extra?: Text[];
        hover?: Text;
        click?: {
          action:
            | "run_command"
            | "suggest_command"
            | "copy_to_clipboard"
            | "open_url"
            | "change_page";
          value: string;
        };
      };

  export interface Item {
    material: string;
    count?: number;
    name?: Text;
    lore?: Text[];
    enchantments?: Record<string, number>;
    damage?: number;
    glint?: boolean;
    model?: number;
    unbreakable?: boolean;
    hide_tooltip?: boolean;
    hide_additional_tooltip?: boolean;
    head?: { uuid?: string; name?: string; texture?: string; signature?: string };
    data?: Record<string, string>;
    map_id?: number;
  }

  export interface Button {
    slot: number;
    item: Item;
    action?: string;
    disabled?: boolean;
    cooldown_ms?: number;
  }

  export interface Menu {
    id: string;
    title: Text;
    rows: number;
    buttons: Button[];
    border?: Item;
    filler?: Item;
    back?: string;
  }

  export interface Interaction {
    menu: string;
    action: string;
    click:
      | "left"
      | "right"
      | "shift_left"
      | "shift_right"
      | "hotbar"
      | "middle"
      | "drop"
      | "drag"
      | "double"
      | "back"
      | "close"
      | "submit"
      | "cancel";
    submission?: {
      id: string;
      values: Record<string, string | number | boolean>;
      reason: string | null;
    };
    slot: number | null;
    button: number;
  }

  export interface Form {
    id: string;
    title: Text;
    timeout_ms?: number;
    return_to_menu?: boolean;
    resume_on_switch?: boolean;
    fields: {
      name: string;
      label: Text;
      when?: { field: string; equals: number | boolean | string };
      input:
        | { type: "text" | "anvil" | "book" | "sign"; min?: number; max?: number }
        | { type: "toggle" }
        | { type: "choice" | "dropdown" | "clickable"; options: string[] }
        | { type: "slider"; min: number; max: number; step?: number }
        | { type: "number"; min: number; max: number };
    }[];
  }

  export interface Timing {
    fade_in?: number;
    stay?: number;
    fade_out?: number;
  }

  export interface Sound {
    position?: [number, number, number];
    volume?: number;
    pitch?: number;
  }

  export interface BarStyle {
    color?: number;
    divisions?: number;
  }

  export interface Audience {
    players?: string[];
    server?: string;
    group?: string;
    region?: number;
    party?: boolean;
    permission?: string;
    exclude?: string[];
  }

  export type BroadcastEffect = Exclude<
    Effect,
    {
      type:
        | "team"
        | "remove_team"
        | "screen_effect"
        | "display"
        | "hide_display"
        | "sidebar"
        | "clear_sidebar"
        | "map"
        | "form"
        | "cancel_form"
        | "menu"
        | "pack"
        | "remove_pack"
        | "close";
    }
  >;

  export interface Display {
    id: string;
    position: [number, number, number];
    content:
      | { type: "text"; text: Text }
      | { type: "item"; item: Item }
      | { type: "block"; state: number }
      | {
          type: "npc";
          npc: {
            name: string;
            skin?: string;
            signature?: string;
            yaw?: number;
            pose?: 0 | 1 | 3 | 5;
            equipment?: Record<number, Item>;
          };
        };
    scale?: [number, number, number];
    billboard?: 0 | 1 | 2 | 3;
    hitbox?: [number, number];
  }

  export type Effect =
    | {
        type: "team";
        team: {
          id: string;
          players: string[];
          color?: number;
          prefix?: Text;
          suffix?: Text;
          hide_name?: boolean;
        };
      }
    | { type: "remove_team"; id: string }
    | { type: "screen_effect"; name: string; duration: number; amplifier?: number }
    | { type: "display"; display: Display }
    | { type: "hide_display"; id: string }
    | { type: "sidebar"; title: Text; lines: Text[] }
    | { type: "clear_sidebar" }
    | {
        type: "map";
        image: {
          id: number;
          asset?: string;
          qr?: string;
          endpoint?: string;
          avatar?: boolean;
          crop?: [number, number, number, number];
          grid?: [number, number];
          overlay?: { asset: string; position: [number, number] };
          label?: {
            font: string;
            value: string;
            position: [number, number];
            size: number;
            color: [number, number, number, number];
          };
        };
      }
    | {
        type: "pack";
        pack: { id: string; url: string; sha1: string; required?: boolean; prompt?: Text };
      }
    | { type: "remove_pack"; id: string }
    | { type: "form"; form: Form }
    | { type: "cancel_form" }
    | { type: "menu"; menu: Menu }
    | { type: "close" }
    | { type: "clear_title" }
    | { type: "chat" | "action_bar"; text: Text }
    | ({ type: "title"; title: Text; subtitle?: Text } & Timing)
    | { type: "tab"; header: Text; footer: Text }
    | ({ type: "boss_bar"; id: string; title: Text; progress: number } & BarStyle)
    | { type: "remove_boss_bar"; id: string }
    | ({ type: "sound"; name: string } & Sound)
    | { type: "stop_sound"; name: string }
    | {
        type: "particle";
        name: string;
        position: [number, number, number];
        spread?: [number, number, number];
        speed?: number;
        count: number;
      };
}

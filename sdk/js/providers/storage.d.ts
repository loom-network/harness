import type { Json } from "harness";

export interface Store {
  get(key: string): Promise<Json | undefined>;
  set(key: string, value: Json, ttl?: number): Promise<void>;
  delete(key: string): Promise<void>;
  close(): void | Promise<void>;
}
export function sqlite(file: string, namespace: string): Promise<Store>;
export function postgres(pool: object, namespace: string): Promise<Store>;
export function mysql(pool: object, namespace: string): Promise<Store>;
export function mongo(collection: object, namespace: string): Store;
export function redis(client: object, namespace: string): Store;

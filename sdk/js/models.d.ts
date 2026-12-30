declare module "harness" {
  export interface FieldOptions {
    type?: "string" | "number" | "integer" | "boolean" | "array" | "object" | "json";
    required?: boolean;
    index?: boolean;
    unique?: boolean;
    default?: Json;
    values?: Json[];
    min?: number;
    max?: number;
  }

  export type ModelType = new () => object;
  export type Reference = ModelType | (() => ModelType);
  export function ref(
    target: Reference,
    options?: { as?: string; required?: boolean },
  ): FieldOptions;
  export function Ref(
    target: Reference,
    options?: { as?: string; required?: boolean },
  ): PropertyDecorator;
  export interface Include {
    [name: string]: boolean | { include: Include };
  }
  export function Model(collection: string): ClassDecorator;
  export function Field(options?: FieldOptions): PropertyDecorator;
  export function Id(target: object, key: string | symbol): void;
  export function Index(target: object, key: string | symbol): void;
  export function Unique(target: object, key: string | symbol): void;

  export type Filter<T> = {
    [K in keyof T]?:
      | T[K]
      | {
          $eq?: T[K];
          $ne?: T[K];
          $gt?: T[K];
          $gte?: T[K];
          $lt?: T[K];
          $lte?: T[K];
          $in?: T[K][];
        };
  };

  export interface Repository<T extends object> {
    create(data: Partial<T>): T;
    findById(id: string, options?: { include?: Include }): Promise<T | undefined>;
    findByIds(ids: readonly string[], options?: { include?: Include }): Promise<T[]>;
    populate(model: T, include: Include): Promise<T>;
    findOne(filter?: Filter<T>, options?: { include?: Include }): Promise<T | undefined>;
    find(
      filter?: Filter<T>,
      options?: {
        include?: Include;
        sort?: Extract<keyof T, string>;
        descending?: boolean;
        offset?: number;
        limit?: number;
      },
    ): Promise<T[]>;
    count(filter?: Filter<T>): Promise<number>;
    insert(document: T, options?: { ttl?: number }): T;
    save(document: T, options?: { ttl?: number }): T;
    update(id: string, patch: Partial<T>): Promise<T | undefined>;
    delete(id: string): void;
  }
}

// Neither field set means it is still loading.
export interface Loaded<T> {
  value?: T;
  error?: string;
}

export const settle = <T>(promise: Promise<T>): Promise<Loaded<T>> =>
  promise.then(
    (value): Loaded<T> => ({ value }),
    (reason: unknown): Loaded<T> => ({ error: String(reason) }),
  );

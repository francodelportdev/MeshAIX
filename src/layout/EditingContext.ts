import { createContext, use } from "react";

/** Tells whether the user can change the model. */
export const EditingContext = createContext(true);

/** Tells whether the user can change the model, which is not possible while the agent works. */
export function useCanEdit(): boolean {
  return use(EditingContext);
}

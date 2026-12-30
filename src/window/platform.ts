/** Tells whether the system draws its own window buttons over the app. */
export function hasNativeButtons(): boolean {
  return navigator.userAgent.includes("Mac");
}

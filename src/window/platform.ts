/** Tells whether the app runs on macOS. */
export function isMac(): boolean {
  return navigator.userAgent.includes("Mac");
}

/** Tells whether the system draws its own window buttons over the app. */
export function hasNativeButtons(): boolean {
  return isMac();
}

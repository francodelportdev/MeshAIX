/** The mark of the app: a small mesh in the shape of an X. */
export function Logo() {
  return (
    <svg
      aria-hidden="true"
      className="h-5 w-6 text-accent"
      viewBox="0 0 24 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinejoin="round"
    >
      <path d="M2 2v16l20-16v16zM2 10h10M22 10H12" />
    </svg>
  );
}

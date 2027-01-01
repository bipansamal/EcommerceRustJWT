import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement>;

export function BagIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M6 7h12l1 13H5L6 7Z" />
      <path d="M9 7V5a3 3 0 0 1 6 0v2" />
    </svg>
  );
}

export function LockIcon({ className = "h-3.5 w-3.5", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <rect x="4" y="11" width="16" height="10" rx="2" />
      <path d="M8 11V7a4 4 0 1 1 8 0v4" />
    </svg>
  );
}

export function UserIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <circle cx="12" cy="8" r="4" />
      <path d="M4 20c0-3.5 3.6-6 8-6s8 2.5 8 6" />
    </svg>
  );
}

export function SearchIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </svg>
  );
}

export function CloseIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M18 6 6 18M6 6l12 12" />
    </svg>
  );
}

export function StarIcon({ className = "h-3.5 w-3.5", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true" {...props}>
      <path d="m12 2.5 2.9 5.9 6.5.9-4.7 4.6 1.1 6.5L12 17.3l-5.8 3.1 1.1-6.5L2.6 9.3l6.5-.9L12 2.5Z" />
    </svg>
  );
}

export function CheckIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M20 6 9 17l-5-5" />
    </svg>
  );
}

export function ArrowRightIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M5 12h14m-6-6 6 6-6 6" />
    </svg>
  );
}

export function EyeIcon({ off = false, className = "h-4 w-4", ...props }: IconProps & { off?: boolean }) {
  return off ? (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M17.9 17.9A10.9 10.9 0 0 1 12 19c-7 0-10-7-10-7a18.5 18.5 0 0 1 5.1-5.9M9.9 4.2A10 10 0 0 1 12 4c7 0 10 8 10 8a18.5 18.5 0 0 1-2.2 3.2" />
      <path d="M14.1 14.1a3 3 0 0 1-4.2-4.2M3 3l18 18" />
    </svg>
  ) : (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
      <circle cx="12" cy="12" r="3" />
    </svg>
  );
}

export function ShieldIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M12 3 4 6v6c0 5 3.4 8.7 8 10 4.6-1.3 8-5 8-10V6l-8-3Z" />
      <path d="m9 12 2 2 4-4" />
    </svg>
  );
}

export function CartIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true">
      <path d="M2 3h3l3 12h11l2-8H6M9 20h.01M18 20h.01" />
    </svg>
  );
}

export function HeartIcon({
  filled = false,
  className = "h-4 w-4",
  ...props
}: IconProps & { filled?: boolean }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
      {...props}
    >
      <path d="M12 21s-7-4.4-9.3-8.6C1 9.2 2.7 5.5 6.4 5.1c2.1-.2 4 .9 5.6 2.8 1.6-1.9 3.5-3 5.6-2.8 3.7.4 5.4 4.1 3.7 7.3C19 16.6 12 21 12 21Z" />
    </svg>
  );
}

export function PrinterIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M6 9V3h12v6" />
      <rect x="4" y="9" width="16" height="8" rx="2" />
      <path d="M6 14h12v7H6z" />
    </svg>
  );
}

export function MapPinIcon({ className = "h-4 w-4", ...props }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className} aria-hidden="true" {...props}>
      <path d="M12 21s6-5.2 6-10.2A6 6 0 1 0 6 10.8C6 15.8 12 21 12 21Z" />
      <circle cx="12" cy="10.5" r="2.2" />
    </svg>
  );
}

/**
 * Flipkart-inspired two-tone vector sticker icon per storefront department.
 * Uses navy strokes with a warm yellow (or white when active) highlight accent.
 */
export function CategoryStickerIcon({
  category,
  active = false,
  className = "h-5 w-5",
}: {
  category: string;
  active?: boolean;
  className?: string;
}) {
  const key = category.trim().toLowerCase();
  const accent = active ? "#FFFFFF" : "#FFC629";
  const ink = "#1167AA";

  if (!key) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <path
          d="M5 8.5h14l-1 11.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 20L5 8.5Z"
          fill={accent}
          fillOpacity="0.35"
          stroke={ink}
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <path d="M8.5 8.5V6.5a3.5 3.5 0 0 1 7 0v2" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
        <path d="M9.5 13.5c.8 1 1.7 1.4 2.5 1.4s1.7-.4 2.5-1.4" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("mobile") || key.includes("phone")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <rect x="7" y="3" width="10" height="18" rx="2" stroke={ink} strokeWidth="1.7" />
        <rect x="9" y="5.5" width="6" height="10.5" rx="0.8" fill={accent} />
        <circle cx="12" cy="18.3" r="0.9" fill={ink} />
      </svg>
    );
  }

  if (key.includes("electronic") || (key.includes("audio") && !key.includes("tv"))) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <path d="M4.5 14v-2a7.5 7.5 0 0 1 15 0v2" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
        <rect x="3.5" y="13.5" width="3.5" height="6" rx="1.2" fill={accent} stroke={ink} strokeWidth="1.6" />
        <rect x="17" y="13.5" width="3.5" height="6" rx="1.2" fill={accent} stroke={ink} strokeWidth="1.6" />
      </svg>
    );
  }

  if (key.includes("tv")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <rect x="3" y="4.5" width="18" height="11.5" rx="1.8" stroke={ink} strokeWidth="1.7" />
        <path d="M4.5 13.5h15" stroke={accent} strokeWidth="2.5" strokeLinecap="round" />
        <path d="M12 16v3.5M8 19.5h8" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("appliance")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <rect x="6" y="3" width="12" height="18" rx="2" stroke={ink} strokeWidth="1.7" />
        <path d="M6 9.5h12" stroke={ink} strokeWidth="1.6" />
        <rect x="8.2" y="5" width="7.6" height="2.6" rx="0.6" fill={accent} />
        <path d="M9 12.5v3" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("kitchen") || key.includes("cook")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <path d="M6.5 10h11v6.5a3 3 0 0 1-3 3h-5a3 3 0 0 1-3-3V10Z" fill={accent} fillOpacity="0.4" stroke={ink} strokeWidth="1.7" />
        <path d="M5 10h14M9 7.5h6a1.5 1.5 0 0 1 1.5 1.5v1h-9V9A1.5 1.5 0 0 1 9 7.5Z" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
        <path d="M10.5 5.5h3" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("home")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <path d="M7.5 4.5h9l1.8 6.5H5.7l1.8-6.5Z" fill={accent} stroke={ink} strokeWidth="1.7" strokeLinejoin="round" />
        <path d="M12 11v8M8.5 19h7" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("workspace") || key.includes("desk")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <rect x="3" y="5" width="18" height="11" rx="1.8" stroke={ink} strokeWidth="1.7" />
        <rect x="5" y="13" width="14" height="1.8" rx="0.6" fill={accent} />
        <path d="M9.5 16v3M14.5 16v3M7.5 19h9" stroke={ink} strokeWidth="1.7" strokeLinecap="round" />
      </svg>
    );
  }

  if (key.includes("accessor") || key.includes("bag") || key.includes("carry")) {
    return (
      <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
        <rect x="6.5" y="6.5" width="11" height="13.5" rx="2.5" stroke={ink} strokeWidth="1.7" />
        <path d="M9.5 6.5V5a2.5 2.5 0 0 1 5 0v1.5" stroke={ink} strokeWidth="1.7" />
        <rect x="8.5" y="12.5" width="7" height="4.5" rx="1" fill={accent} stroke={ink} strokeWidth="1.5" />
      </svg>
    );
  }

  return (
    <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
      <rect x="4.5" y="5.5" width="15" height="13" rx="2" stroke={ink} strokeWidth="1.7" />
      <path d="M4.5 10h15" stroke={ink} strokeWidth="1.6" />
      <rect x="7" y="12.5" width="10" height="3.2" rx="0.8" fill={accent} />
    </svg>
  );
}

import { useEffect, useRef, useState } from "react";
import { useAuthStore } from "../store/authStore";
import { CartIcon, CheckIcon, CloseIcon, EyeIcon } from "./Icons";

interface AuthModalProps {
  onSuccess: (message: string) => void;
}

const inputClass =
  "mt-1.5 w-full rounded-lg border border-[#E2EAF1] bg-white px-3.5 py-2.5 text-sm text-[#0B2239] placeholder:text-[#607487]/65 transition focus:border-[#1167AA] focus:bg-white focus:outline-none focus-visible:ring-2 focus-visible:ring-[#1167AA]/25";

export function AuthModal({ onSuccess }: AuthModalProps) {
  const {
    modalOpen,
    modalMode,
    modalReason,
    closeAuthModal,
    setModalMode,
    signIn,
    signUp,
  } = useAuthStore();

  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const firstInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!modalOpen) return;
    setError(null);
    setSubmitting(false);
    const id = requestAnimationFrame(() => firstInputRef.current?.focus());
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeAuthModal();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      cancelAnimationFrame(id);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [modalOpen, modalMode, closeAuthModal]);

  if (!modalOpen) return null;

  const isSignUp = modalMode === "signup";

  const switchMode = (nextMode: "signin" | "signup") => {
    if (submitting) return;
    setError(null);
    setModalMode(nextMode);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (submitting) return;
    setError(null);

    if (isSignUp) {
      if (password !== confirmPassword) {
        setError("Passwords do not match.");
        return;
      }
      setSubmitting(true);
      const res = await signUp({ name, email, password });
      setSubmitting(false);
      if (!res.ok) {
        setError(res.error ?? "Unable to create account.");
        return;
      }
      setName("");
      setEmail("");
      setPassword("");
      setConfirmPassword("");
      onSuccess(`Welcome to UrbanMarket, ${res.user?.name ?? "member"}! Your cart is ready.`);
      return;
    }

    setSubmitting(true);
    const res = await signIn({ email, password });
    setSubmitting(false);
    if (!res.ok) {
      setError(res.error ?? "Unable to sign in.");
      return;
    }
    setEmail("");
    setPassword("");
    onSuccess(`Signed in as ${res.user?.name ?? "member"}.`);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-[#12233a]/55 p-4 backdrop-blur-sm"
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget && !submitting) closeAuthModal();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="auth-modal-title"
        className="relative grid w-full max-w-2xl overflow-hidden rounded-xl border border-[#e3e9f0] bg-white shadow-2xl md:grid-cols-[0.88fr_1.12fr]"
      >
        {/* Editorial Left Panel */}
        <div className="hidden flex-col justify-between bg-[#1167AA] p-8 text-[#ffffff] md:flex">
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-md border border-white/15 bg-white/10 px-3 py-1 text-[11px] font-medium tracking-wider text-[#FFC629]">
              <CartIcon className="h-4 w-4 shrink-0" />
              Member Access
            </span>
            <h2 className="mt-5 text-3xl font-bold leading-tight tracking-tight text-white">
              Ready to buy? Your bag comes with you.
            </h2>
            <p className="mt-3 text-sm leading-relaxed text-slate-200">
              Sign in or create an UrbanMarket account when checking out. Items already in your cart are saved automatically.
            </p>
          </div>

          <ul className="space-y-3 border-t border-white/15 pt-6 text-xs text-slate-200">
            <li className="flex items-center gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/15 text-[#FFC629]">
                <CheckIcon className="h-3 w-3" />
              </span>
              Persistent personal shopping cart
            </li>
            <li className="flex items-center gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/15 text-[#FFC629]">
                <CheckIcon className="h-3 w-3" />
              </span>
              Distance-based delivery across Nepal
            </li>
            <li className="flex items-center gap-2.5">
              <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/15 text-[#FFC629]">
                <CheckIcon className="h-3 w-3" />
              </span>
              Order history &amp; warranty tracking
            </li>
          </ul>
        </div>

        {/* Form Right Panel */}
        <div className="p-6 sm:p-8">
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="text-xs font-semibold tracking-wider text-[#1167AA]">
                UrbanMarket Account
              </p>
              <h2 id="auth-modal-title" className="mt-1 text-2xl font-bold tracking-tight text-[#0B2239]">
                {isSignUp ? "Create your account" : "Welcome back"}
              </h2>
            </div>
            <button
              type="button"
              onClick={closeAuthModal}
              disabled={submitting}
              aria-label="Close authentication modal"
              className="rounded-full p-2 text-[#5b6b80] transition hover:bg-[#f4f7fb] hover:text-[#12233a] focus-visible:outline-2 focus-visible:outline-[#12233a] disabled:opacity-50"
            >
              <CloseIcon />
            </button>
          </div>

          {modalReason && (
            <div className="mt-4 flex items-start gap-2.5 rounded-xl border border-[#E9D7CE] bg-[#FDF6F2] px-3.5 py-2.5 text-xs font-medium text-[#8C3D21]">
              <CartIcon className="h-4 w-4 shrink-0" />
              <span>{modalReason}</span>
            </div>
          )}

          {/* Mode Tabs */}
          <div className="mt-5 grid grid-cols-2 rounded-xl bg-[#f4f7fb] p-1" role="tablist" aria-label="Authentication mode">
            <button
              type="button"
              role="tab"
              aria-selected={!isSignUp}
              onClick={() => switchMode("signin")}
              className={`rounded-lg py-2 text-sm font-semibold transition ${
                !isSignUp
                  ? "bg-white text-[#12233a] shadow-sm"
                  : "text-[#5b6b80] hover:text-[#12233a]"
              }`}
            >
              Sign In
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={isSignUp}
              onClick={() => switchMode("signup")}
              className={`rounded-lg py-2 text-sm font-semibold transition ${
                isSignUp
                  ? "bg-white text-[#12233a] shadow-sm"
                  : "text-[#5b6b80] hover:text-[#12233a]"
              }`}
            >
              Sign Up
            </button>
          </div>

          <form onSubmit={handleSubmit} className="mt-5 space-y-4" noValidate>
            {isSignUp && (
              <div>
                <label htmlFor="auth-name" className="block text-xs font-semibold text-[#33465f]">
                  Full Name
                </label>
                <input
                  ref={firstInputRef}
                  id="auth-name"
                  type="text"
                  autoComplete="name"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Aarav Gurung"
                  className={inputClass}
                />
              </div>
            )}

            <div>
              <label htmlFor="auth-email" className="block text-xs font-semibold text-[#33465f]">
                Email Address
              </label>
              <input
                ref={isSignUp ? undefined : firstInputRef}
                id="auth-email"
                type="email"
                autoComplete="email"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="you@example.com"
                className={inputClass}
              />
            </div>

            <div>
              <label htmlFor="auth-password" className="block text-xs font-semibold text-[#33465f]">
                Password
              </label>
              <div className="relative">
                <input
                  id="auth-password"
                  type={showPassword ? "text" : "password"}
                  autoComplete={isSignUp ? "new-password" : "current-password"}
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={isSignUp ? "At least 8 characters" : "Enter your password"}
                  className={`${inputClass} pr-10`}
                />
                <button
                  type="button"
                  onClick={() => setShowPassword((v) => !v)}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  className="absolute right-2.5 top-1/2 -translate-y-1/2 pt-1 text-[#66768c] hover:text-[#12233a]"
                >
                  <EyeIcon off={showPassword} />
                </button>
              </div>
            </div>

            {isSignUp && (
              <div>
                <label htmlFor="auth-confirm-password" className="block text-xs font-semibold text-[#33465f]">
                  Confirm Password
                </label>
                <input
                  id="auth-confirm-password"
                  type={showPassword ? "text" : "password"}
                  autoComplete="new-password"
                  required
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                  placeholder="Re-enter your password"
                  className={inputClass}
                />
              </div>
            )}

            {error && (
              <p role="alert" className="rounded-xl border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-800">
                {error}
              </p>
            )}

            <button
              type="submit"
              disabled={submitting}
              className="w-full rounded-lg bg-[#1167AA] px-5 py-3 text-sm font-semibold text-white transition hover:bg-[#064C7B] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#1167AA] disabled:cursor-not-allowed disabled:opacity-60"
            >
              {submitting
                ? isSignUp
                  ? "Creating account..."
                  : "Signing in..."
                : isSignUp
                  ? "Create Account & Continue"
                  : "Sign In & Continue"}
            </button>
          </form>
        </div>
      </div>
    </div>
  );
}

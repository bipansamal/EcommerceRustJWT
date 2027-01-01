interface FooterProps {
  categories?: string[];
  onSelectCategory?: (category: string) => void;
}

export function Footer({ onSelectCategory }: FooterProps) {
  const goCatalog = (cat = "") => {
    onSelectCategory?.(cat);
    document.getElementById("all-products")?.scrollIntoView?.({ behavior: "smooth" });
  };

  return (
    <footer id="footer" className="border-t border-[#E2EAF1] bg-[#1167AA] pb-20 text-slate-200 md:pb-0">
      {/* 4 Organized Footer Columns */}
      <div className="mx-auto max-w-7xl px-4 py-8 sm:px-6 sm:py-14">
        <div className="grid gap-7 sm:grid-cols-2 sm:gap-10 lg:grid-cols-[1.35fr_1fr_1fr_1.15fr]">
          {/* Column 1: URBANMARKET */}
          <div>
            <a href="#top" className="inline-block text-xl font-extrabold tracking-tight text-white">
              Urban<span className="font-bold text-[#FFC629]">Market</span>
            </a>
            <p className="mt-3 max-w-xs text-xs leading-relaxed text-slate-300">
              Electronics, home appliances, and daily lifestyle essentials delivered across Nepal with transparent distance-based shipping from our Kathmandu hub.
            </p>
            <div className="mt-5 flex items-center gap-2.5">
              <a
                href="#footer"
                aria-label="UrbanMarket on Facebook"
                className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/15 bg-white/5 text-slate-200 transition hover:border-[#FFC629] hover:text-[#FFC629]"
              >
                <svg viewBox="0 0 24 24" fill="currentColor" className="h-3.5 w-3.5" aria-hidden="true">
                  <path d="M14 13.5h2.5l1-4H14v-2c0-1.03 0-2 2-2h1.5V2.14c-.326-.043-1.557-.14-2.857-.14C11.928 2 10 3.657 10 6.7v2.8H7v4h3V22h4v-8.5z" />
                </svg>
              </a>
              <a
                href="#footer"
                aria-label="UrbanMarket on Instagram"
                className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/15 bg-white/5 text-slate-200 transition hover:border-[#FFC629] hover:text-[#FFC629]"
              >
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" className="h-3.5 w-3.5" aria-hidden="true">
                  <rect x="3" y="3" width="18" height="18" rx="5" />
                  <circle cx="12" cy="12" r="4" />
                  <circle cx="17.5" cy="6.5" r="0.8" fill="currentColor" />
                </svg>
              </a>
              <a
                href="#footer"
                aria-label="UrbanMarket on YouTube"
                className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/15 bg-white/5 text-slate-200 transition hover:border-[#FFC629] hover:text-[#FFC629]"
              >
                <svg viewBox="0 0 24 24" fill="currentColor" className="h-3.5 w-3.5" aria-hidden="true">
                  <path d="M21.5 7.2a2.7 2.7 0 0 0-1.9-1.9C17.9 4.8 12 4.8 12 4.8s-5.9 0-7.6.5a2.7 2.7 0 0 0-1.9 1.9C2 8.9 2 12 2 12s0 3.1.5 4.8a2.7 2.7 0 0 0 1.9 1.9c1.7.5 7.6.5 7.6.5s5.9 0 7.6-.5a2.7 2.7 0 0 0 1.9-1.9c.5-1.7.5-4.8.5-4.8s0-3.1-.5-4.8ZM10 15.1V8.9l5.2 3.1-5.2 3.1Z" />
                </svg>
              </a>
            </div>
          </div>

          {/* Column 2: CUSTOMER SERVICE */}
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-white">
              Customer Service
            </h3>
            <ul className="mt-4 space-y-2.5 text-xs text-slate-300">
              <li><a href="#footer" className="transition hover:text-[#FFC629]">Contact Us</a></li>
              <li><a href="#catalog" className="transition hover:text-[#FFC629]">Help Center</a></li>
              <li><a href="#all-products" className="transition hover:text-[#FFC629]">Shipping Information</a></li>
              <li><a href="#catalog" className="transition hover:text-[#FFC629]">Returns and Refunds</a></li>
              <li><a href="#catalog" className="transition hover:text-[#FFC629]">Frequently Asked Questions</a></li>
            </ul>
          </div>

          {/* Column 3: QUICK LINKS */}
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-white">
              Quick Links
            </h3>
            <ul className="mt-4 space-y-2.5 text-xs text-slate-300">
              <li><a href="#top" className="transition hover:text-[#FFC629]">Home</a></li>
              <li>
                <button
                  type="button"
                  onClick={() => goCatalog("")}
                  className="text-left transition hover:text-[#FFC629]"
                >
                  All Products
                </button>
              </li>
              <li><a href="#catalog" className="transition hover:text-[#FFC629]">Categories</a></li>
              <li><a href="#footer" className="transition hover:text-[#FFC629]">About Us</a></li>
              <li><a href="#footer" className="transition hover:text-[#FFC629]">Privacy Policy</a></li>
              <li><a href="#footer" className="transition hover:text-[#FFC629]">Terms and Conditions</a></li>
            </ul>
          </div>

          {/* Column 4: CONTACT INFORMATION */}
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-white">
              Contact Information
            </h3>
            <ul className="mt-4 space-y-2.5 text-xs leading-relaxed text-slate-300">
              <li>
                <span className="font-semibold text-white">Email:</span>{" "}
                support@urbanmarket.com.np
              </li>
              <li>
                <span className="font-semibold text-white">Phone:</span>{" "}
                +977 01-5550199
              </li>
              <li>
                <span className="font-semibold text-white">Hub Address:</span>{" "}
                Kathmandu Hub, Bagmati Province, Nepal
              </li>
              <li>
                <span className="font-semibold text-white">Support Hours:</span>{" "}
                Sun - Fri, 9:00 AM - 6:00 PM NPT
              </li>
            </ul>
          </div>
        </div>

        {/* Bottom Copyright & Payment Methods */}
        <div className="mt-10 flex flex-col items-center justify-between gap-4 border-t border-white/15 pt-6 text-xs text-slate-300 sm:flex-row">
          <div className="flex flex-wrap items-center gap-3">
            <p>© {new Date().getFullYear()} UrbanMarket Nepal. All rights reserved.</p>
            <a href="#footer" className="hover:text-[#FFC629]">Privacy</a>
            <a href="#footer" className="hover:text-[#FFC629]">Terms</a>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-[11px] font-semibold text-white">
            <span className="rounded border border-white/20 bg-white/10 px-2.5 py-1">Cash on Delivery (COD)</span>
            <button
              type="button"
              onClick={() => window.scrollTo({ top: 0, behavior: "smooth" })}
              className="ml-1 rounded border border-[#FFC629]/50 bg-[#FFC629]/15 px-2.5 py-1 text-[#FFC629] transition hover:bg-[#FFC629] hover:text-[#0B2239]"
            >
              Back to top ↑
            </button>
          </div>
        </div>
      </div>
    </footer>
  );
}

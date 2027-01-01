import { useCallback, useEffect, useState } from "react";

const BANNERS = [
  { src: "/images/cg-banner.jpeg", alt: "FonePay Cashback Bash — 20% cashback up to Rs. 300" },
  { src: "/images/banner-motorola.jpeg", alt: "Motorola New Year offer" },
  { src: "/images/banner-lg.jpg", alt: "LG brand banner" },
  { src: "/images/banner-nothing.jpeg", alt: "Nothing 3a New Year offer" },
  { src: "/images/banner-cg-home.jpg", alt: "CG Home Appliances" },
  { src: "/images/banner-mobiles.jpeg", alt: "Mobiles offer" },
];

interface HeroProps {
  products?: unknown[];
  onQuickView?: (product: never) => void;
  onSelectCategory?: (category: string) => void;
  onOpenCart?: () => void;
}

/** Exact CG Digital promotional banner carousel (same images and rounded frame as cgdigital.com.np). */
export function Hero(_props: HeroProps) {
  const [active, setActive] = useState(0);
  const [paused, setPaused] = useState(false);

  const goNext = useCallback(() => setActive((i) => (i + 1) % BANNERS.length), []);
  const goPrev = useCallback(() => setActive((i) => (i - 1 + BANNERS.length) % BANNERS.length), []);

  useEffect(() => {
    if (paused || BANNERS.length <= 1) return;
    const timer = window.setInterval(goNext, 6000);
    return () => window.clearInterval(timer);
  }, [paused, goNext]);

  const slide = BANNERS[active];

  return (
    <section
      id="top"
      aria-roledescription="carousel"
      aria-label="Featured promotions"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      className="relative mx-auto mt-4 w-[calc(100%-1.5rem)] max-w-[1320px] overflow-hidden rounded-[20px] bg-[#DCEEFB] sm:mt-5 sm:w-[calc(100%-3rem)]"
    >
      <img
        key={slide.src}
        src={slide.src}
        alt={slide.alt}
        className="block h-auto w-full object-cover transition-opacity duration-500"
      />
      {BANNERS.length > 1 && (
        <>
          <button
            type="button"
            onClick={goPrev}
            aria-label="Previous slide"
            className="absolute left-3 top-1/2 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full bg-white/90 text-[#0B2239] shadow-sm transition hover:bg-white sm:left-5 sm:h-11 sm:w-11"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5" aria-hidden="true">
              <path d="m15 18-6-6 6-6" />
            </svg>
          </button>
          <button
            type="button"
            onClick={goNext}
            aria-label="Next slide"
            className="absolute right-3 top-1/2 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full bg-white/90 text-[#0B2239] shadow-sm transition hover:bg-white sm:right-5 sm:h-11 sm:w-11"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5" aria-hidden="true">
              <path d="m9 18 6-6-6-6" />
            </svg>
          </button>
          <div className="absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-2 sm:bottom-4">
            {BANNERS.map((b, i) => (
              <button
                key={b.src}
                type="button"
                onClick={() => setActive(i)}
                aria-label={`Go to slide ${i + 1}`}
                aria-current={i === active}
                className={`h-2 rounded-full transition-all ${
                  i === active ? "w-7 bg-[#0B2239]" : "w-2 bg-[#8DA0B0]/60 hover:bg-[#0B2239]/50"
                }`}
              />
            ))}
          </div>
        </>
      )}
    </section>
  );
}

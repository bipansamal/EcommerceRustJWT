const CATEGORY_TINTS = [
  { card: "bg-[#EEF5FC]", pill: "bg-[#EEF5FC] text-[#1167AA]", border: "border-[#D6E6F7]" },
  { card: "bg-[#EAF5EF]", pill: "bg-[#EAF5EF] text-[#0F8A4F]", border: "border-[#CCE7D8]" },
  { card: "bg-[#FEF7E6]", pill: "bg-[#FEF7E6] text-[#9A6700]", border: "border-[#F7E5B7]" },
  { card: "bg-[#F3EEFA]", pill: "bg-[#F3EEFA] text-[#5B3D99]", border: "border-[#E3D6F5]" },
  { card: "bg-[#FCEEF2]", pill: "bg-[#FCEEF2] text-[#A62849]", border: "border-[#F5D3DD]" },
  { card: "bg-[#ECFAF8]", pill: "bg-[#ECFAF8] text-[#0E746B]", border: "border-[#CBEFE9]" },
  { card: "bg-[#FFF3EB]", pill: "bg-[#FFF3EB] text-[#A54B14]", border: "border-[#F7DEC9]" },
  { card: "bg-[#EFF3F8]", pill: "bg-[#EFF3F8] text-[#334155]", border: "border-[#DCE3EE]" },
] as const;

const KNOWN_CATEGORY_INDEX: Record<string, number> = {
  appliances: 0,
  electronics: 1,
  "tv & audio": 2,
  mobiles: 3,
  kitchen: 4,
  home: 5,
  accessories: 6,
  workspace: 7,
};

export function getEntityHighlight(label: string) {
  const clean = label.trim().toLowerCase();
  if (clean in KNOWN_CATEGORY_INDEX) {
    return CATEGORY_TINTS[KNOWN_CATEGORY_INDEX[clean]];
  }
  let hash = 0;
  for (let i = 0; i < clean.length; i += 1) {
    hash = (hash * 31 + clean.charCodeAt(i)) >>> 0;
  }
  return CATEGORY_TINTS[hash % CATEGORY_TINTS.length];
}

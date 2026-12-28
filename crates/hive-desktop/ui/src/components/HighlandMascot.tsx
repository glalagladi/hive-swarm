interface HighlandMascotProps {
  className?: string;
}

export function HighlandMascot({ className }: HighlandMascotProps) {
  const body = "M112 105 Q124 96 136 100 Q146 90 160 98 Q174 88 188 98 Q204 90 218 102 Q236 96 248 110 Q266 110 270 128 L266 138 Q274 144 266 151 Q272 160 260 164 Q264 176 250 176 Q252 188 238 184 Q234 196 220 188 Q214 200 202 190 Q192 200 182 190 Q170 200 160 188 Q148 198 140 186 Q126 194 120 182 Q106 186 106 172 Q94 174 98 160 Q88 154 98 144 Q90 132 102 124 Q96 114 112 105 Z";
  return (
    <svg
      className={className}
      viewBox="0 0 320 240"
      xmlns="http://www.w3.org/2000/svg"
      role="img"
      aria-label="A reddish-brown Highland cow with wide horns and a long shaggy fringe"
    >
      <ellipse cx="170" cy="211" rx="122" ry="10" fill="var(--mascot-ground, #d8d1c4)" opacity="0.55" />
      <path d="M262 119 Q288 110 282 145" fill="none" stroke="var(--mascot-fur-dark, #64402c)" strokeWidth="8" strokeLinecap="round" />
      <path d="M276 137 L286 146 L278 154 L270 145 Z" fill="var(--mascot-fringe, #74472f)" />
      <path d="M136 164 L132 202 M174 170 L172 204 M226 168 L230 202 M252 160 L258 198" fill="none" stroke="var(--mascot-fur-dark, #64402c)" strokeWidth="15" strokeLinecap="round" />
      <path d="M121 202 H143 M161 204 H183 M219 202 H241 M248 198 H268" fill="none" stroke="var(--mascot-hoof, #342d28)" strokeWidth="9" strokeLinecap="round" />
      <path d={body} fill="var(--mascot-fur-dark, #64402c)" stroke="var(--mascot-fur-dark, #64402c)" strokeWidth="10" strokeLinejoin="round" opacity="0.55" />
      <path d={body} fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M136 116 Q146 106 156 116 T176 116 T196 116 T216 116 T236 118 M126 140 Q136 130 146 140 T166 140 T186 140 T206 140 T226 140 T246 140 M136 162 Q146 152 156 162 T176 162 T196 162 T216 162 T236 162" fill="none" stroke="var(--mascot-fur-light, #c18a5a)" strokeWidth="4" strokeLinecap="round" opacity="0.6" />
      <path d="M55 91 Q36 82 38 103 Q44 117 65 108 M132 86 Q154 76 153 99 Q147 113 130 105" fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M55 94 Q45 91 46 101 Q51 107 61 103 M137 91 Q147 85 147 96 Q143 103 135 101" fill="none" stroke="var(--mascot-muzzle, #d9b98c)" strokeWidth="3" strokeLinecap="round" opacity="0.65" />
      <path d="M82 74 C60 70 38 66 20 58 C12 55 8 48 10 42 C18 48 30 48 42 52 C58 56 72 60 88 64 Z" fill="var(--mascot-horn, #e8dcc4)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M112 66 C132 56 152 52 172 50 C186 48 196 42 198 34 C204 44 198 56 184 62 C160 70 138 76 124 80 Z" fill="var(--mascot-horn, #e8dcc4)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M76 65 C56 62 34 56 16 46 M120 66 C142 58 166 54 192 42" fill="none" stroke="var(--mascot-horn-shade, #c7b693)" strokeWidth="2.5" strokeLinecap="round" />
      <path d="M62 62 L74 54 L86 58 L98 50 L112 58 L126 66 L132 80 L128 90 L136 100 L128 110 L134 122 L124 130 L128 144 L116 148 L112 162 L98 156 L88 166 L76 156 L62 160 L58 146 L46 142 L50 128 L42 118 L50 106 L44 94 L54 84 Z" fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M58 70 Q70 54 84 60 Q96 50 108 60 Q124 62 130 78 L126 96 Q132 110 122 122 Q126 138 114 146 Q110 160 100 154 Q92 166 84 154 Q70 162 66 148 Q52 150 54 136 Q44 128 52 116 Q44 102 54 92 Z" fill="var(--mascot-fringe, #74472f)" />
      <path d="M66 72 Q60 92 68 108 T64 140 M82 64 Q76 86 84 102 T80 138 M98 62 Q92 84 100 100 T96 132 M114 70 Q108 90 116 106 T110 136" fill="none" stroke="var(--mascot-fur-light, #c18a5a)" strokeWidth="3.5" strokeLinecap="round" opacity="0.6" />
      <ellipse cx="76" cy="146" rx="28" ry="19" fill="var(--mascot-muzzle, #d9b98c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" />
      <ellipse cx="62" cy="140" rx="13" ry="9" fill="var(--mascot-nose, #5b4638)" />
      <ellipse cx="57" cy="138" rx="2.3" ry="1.8" fill="var(--mascot-muzzle, #d9b98c)" />
      <ellipse cx="67" cy="137" rx="2.3" ry="1.8" fill="var(--mascot-muzzle, #d9b98c)" />
      <path d="M63 154 Q76 161 89 152" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinecap="round" />
      <circle cx="110" cy="121" r="4.5" fill="var(--mascot-outline, #49362a)" />
      <circle cx="111.3" cy="119.7" r="1.4" fill="var(--mascot-eye, #fffaf0)" />
      <path d="M103 101 Q100 113 106 124 M116 102 Q122 114 116 126" fill="none" stroke="var(--mascot-fringe, #74472f)" strokeWidth="5" strokeLinecap="round" />
      <path d="M103 114 Q110 110 117 114" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}

export function HighlandMark({ className }: HighlandMascotProps) {
  return (
    <svg className={className} viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Highland cattle with wide horns and a shaggy fringe">
      <path d="M14 27 Q5 24 7 33 Q11 39 19 34 M50 26 Q59 22 58 32 Q54 38 47 34" fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="1.5" />
      <path d="M25 24 C16 24 8 21 3 15 C8 16 17 17 26 18 L28 27 Z M39 19 C48 17 56 16 62 12 C60 20 53 26 42 29 L38 26 Z" fill="var(--mascot-horn, #e8dcc4)" stroke="var(--mascot-outline, #49362a)" strokeWidth="1.5" strokeLinejoin="round" />
      <ellipse cx="32" cy="35" rx="20" ry="21" fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="1.7" />
      <path d="M14 26 L9 31 L14 34 L10 40 L16 42 M50 25 L55 31 L50 35 L54 41 L48 44" fill="var(--mascot-fur, #9a5f3c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="1.5" strokeLinejoin="round" />
      <path d="M17 20 Q24 13 31 18 Q39 13 46 21 L45 31 Q49 38 43 43 Q40 51 34 47 Q28 54 24 47 Q16 49 17 41 Q11 36 16 30 Z" fill="var(--mascot-fringe, #74472f)" />
      <path d="M21 20 Q18 29 22 36 T20 44 M29 18 Q26 28 30 35 T28 45 M38 19 Q35 28 39 35 T37 44 M45 23 Q43 31 46 38" fill="none" stroke="var(--mascot-fur-light, #c18a5a)" strokeWidth="1.4" strokeLinecap="round" opacity="0.45" />
      <ellipse cx="29" cy="49" rx="11.5" ry="7.5" fill="var(--mascot-muzzle, #d9b98c)" />
      <ellipse cx="24" cy="46" rx="5.5" ry="4" fill="var(--mascot-nose, #5b4638)" />
      <ellipse cx="22" cy="45" rx="0.9" ry="0.7" fill="var(--mascot-muzzle, #d9b98c)" />
      <ellipse cx="26" cy="45" rx="0.9" ry="0.7" fill="var(--mascot-muzzle, #d9b98c)" />
      <circle cx="40" cy="39" r="2.1" fill="var(--mascot-outline, #49362a)" />
      <circle cx="40.7" cy="38.3" r="0.7" fill="var(--mascot-eye, #fffaf0)" />
      <path d="M35 27 Q32 36 37 43 M44 27 Q47 35 43 42" fill="none" stroke="var(--mascot-fringe, #74472f)" strokeWidth="2.8" strokeLinecap="round" />
      <path d="M24 54 Q29 56 34 53" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="1.2" strokeLinecap="round" />
    </svg>
  );
}

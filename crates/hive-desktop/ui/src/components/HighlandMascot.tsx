interface HighlandMascotProps {
  className?: string;
}

export function HighlandMascot({ className }: HighlandMascotProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 320 240"
      xmlns="http://www.w3.org/2000/svg"
      role="img"
      aria-label="A shaggy Highland cow with curved horns resting in a pasture"
    >
      <ellipse cx="170" cy="211" rx="122" ry="10" fill="var(--mascot-ground, #d8d1c4)" opacity="0.55" />
      <path d="M262 116 Q288 108 280 142" fill="none" stroke="var(--mascot-fur-dark, #67462f)" strokeWidth="8" strokeLinecap="round" />
      <path d="M132 164 L128 202 M172 170 L170 204 M228 168 L232 202 M254 160 L260 198" fill="none" stroke="var(--mascot-fur-dark, #67462f)" strokeWidth="13" strokeLinecap="round" />
      <path d="M117 202 H139 M159 204 H181 M221 202 H243 M250 198 H270" fill="none" stroke="var(--mascot-hoof, #342d28)" strokeWidth="8" strokeLinecap="round" />
      <path
        d="M106 102 C126 82 169 82 199 91 C229 87 259 103 267 127 L262 145 L268 153 L257 158 L262 169 L247 171 L249 182 L232 180 L228 190 L211 184 L202 193 L187 185 L174 194 L160 185 L145 191 L134 180 L116 184 L112 170 L98 172 L101 156 L91 150 L100 136 L93 123 Z"
        fill="var(--mascot-fur, #9b6a45)"
        stroke="var(--mascot-outline, #49362a)"
        strokeWidth="3"
        strokeLinejoin="round"
      />
      <path d="M148 102 Q170 94 191 102 M197 119 Q220 108 244 119 M133 145 Q151 134 169 143 M203 158 Q222 145 244 154" fill="none" stroke="var(--mascot-fur-light, #bd8b5f)" strokeWidth="7" strokeLinecap="round" opacity="0.75" />
      <path d="M55 91 Q35 82 39 103 Q45 116 65 108 M132 86 Q154 76 151 99 Q145 111 130 105" fill="var(--mascot-fur, #9b6a45)" stroke="var(--mascot-outline, #49362a)" strokeWidth="3" strokeLinejoin="round" />
      <path d="M76 76 C55 65 48 48 58 35 C55 53 69 59 84 62 M112 65 C127 45 149 45 158 59 C141 53 131 67 124 79" fill="none" stroke="var(--mascot-horn, #e8dcc4)" strokeWidth="10" strokeLinecap="round" />
      <path d="M76 76 C55 65 48 48 58 35 M112 65 C127 45 149 45 158 59" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" strokeLinecap="round" opacity="0.45" />
      <path
        d="M65 63 L79 55 L91 59 L105 53 L119 62 L132 72 L136 88 L130 96 L137 107 L128 116 L133 130 L121 137 L122 151 L108 153 L101 165 L87 158 L74 165 L65 153 L52 154 L50 140 L40 133 L47 120 L41 108 L50 98 L46 83 Z"
        fill="var(--mascot-fur, #9b6a45)"
        stroke="var(--mascot-outline, #49362a)"
        strokeWidth="3"
        strokeLinejoin="round"
      />
      <path
        d="M58 72 L72 63 L84 68 L96 60 L110 67 L124 76 L120 91 L126 101 L116 110 L119 124 L106 130 L101 145 L88 137 L77 146 L69 132 L57 135 L60 119 L51 111 L59 99 L53 87 Z"
        fill="var(--mascot-fringe, #80543a)"
      />
      <path d="M68 72 L72 104 M84 67 L82 111 M100 66 L96 103 M115 75 L109 111" fill="none" stroke="var(--mascot-fur-light, #bd8b5f)" strokeWidth="4" strokeLinecap="round" opacity="0.65" />
      <ellipse cx="76" cy="139" rx="31" ry="22" fill="var(--mascot-muzzle, #d9b98c)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" />
      <ellipse cx="61" cy="133" rx="14" ry="10" fill="var(--mascot-nose, #5b4638)" />
      <ellipse cx="56" cy="131" rx="2.5" ry="2" fill="var(--mascot-muzzle, #d9b98c)" />
      <ellipse cx="66" cy="130" rx="2.5" ry="2" fill="var(--mascot-muzzle, #d9b98c)" />
      <path d="M63 150 Q76 157 89 148" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="2.5" strokeLinecap="round" />
      <circle cx="103" cy="116" r="5" fill="var(--mascot-outline, #49362a)" />
      <circle cx="104.5" cy="114.5" r="1.5" fill="var(--mascot-eye, #fffaf0)" />
      <path d="M96 107 Q103 103 110 107" fill="none" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
}

export function HighlandMark({ className }: HighlandMascotProps) {
  return (
    <svg className={className} viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Highland cattle">
      <path d="M20 22 C9 18 7 9 12 5 C11 14 17 15 23 16 M43 17 C50 8 58 10 58 16 C51 12 48 20 45 24" fill="none" stroke="var(--mascot-horn, #e8dcc4)" strokeWidth="5" strokeLinecap="round" />
      <path d="M17 17 L25 13 L32 16 L40 13 L48 20 L50 32 L46 39 L48 48 L40 50 L36 58 L28 54 L20 58 L17 50 L10 47 L13 38 L9 31 L14 25 Z" fill="var(--mascot-fringe, #80543a)" stroke="var(--mascot-outline, #49362a)" strokeWidth="2" strokeLinejoin="round" />
      <path d="M20 18 L22 36 M29 17 L28 39 M38 17 L36 37 M45 22 L41 38" stroke="var(--mascot-fur-light, #bd8b5f)" strokeWidth="2.5" strokeLinecap="round" />
      <ellipse cx="29" cy="46" rx="15" ry="10" fill="var(--mascot-muzzle, #d9b98c)" />
      <ellipse cx="24" cy="43" rx="7" ry="5" fill="var(--mascot-nose, #5b4638)" />
      <circle cx="39" cy="36" r="2.5" fill="var(--mascot-outline, #49362a)" />
      <circle cx="39.7" cy="35.3" r="0.8" fill="var(--mascot-eye, #fffaf0)" />
    </svg>
  );
}

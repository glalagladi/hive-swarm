interface BeeMascotProps {
  className?: string;
}

export function BeeMascot({ className }: BeeMascotProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 240 180"
      xmlns="http://www.w3.org/2000/svg"
      role="img"
      aria-label="A small bee resting beside a honeycomb"
    >
      <polygon
        points="194,24 230,45 230,87 194,108 158,87 158,45"
        fill="#F2C14E"
        stroke="#2D2A26"
        strokeWidth="4"
        strokeLinejoin="round"
      />
      <polygon
        points="194,42 214,53 214,76 194,88 174,76 174,53"
        fill="#F7F5F0"
        stroke="#2D2A26"
        strokeWidth="3"
        strokeLinejoin="round"
      />
      <ellipse
        cx="118"
        cy="54"
        rx="30"
        ry="17"
        transform="rotate(25 118 54)"
        fill="#FFFCF4"
        stroke="#8A8174"
        strokeWidth="2"
      />
      <ellipse
        cx="156"
        cy="58"
        rx="27"
        ry="16"
        transform="rotate(-20 156 58)"
        fill="#FFFCF4"
        stroke="#8A8174"
        strokeWidth="2"
      />
      <path d="M178 108 L198 100 L180 118 Z" fill="#2D2A26" />
      <ellipse cx="132" cy="108" rx="49" ry="35" fill="#2D2A26" />
      <ellipse cx="132" cy="108" rx="44" ry="30" fill="#F2C14E" />
      <clipPath id="bee-body-clip">
        <ellipse cx="132" cy="108" rx="44" ry="30" />
      </clipPath>
      <g clipPath="url(#bee-body-clip)" fill="#2D2A26">
        <rect x="116" y="74" width="9" height="68" />
        <rect x="140" y="74" width="9" height="68" />
      </g>
      <path
        d="M112 138 L104 154 M140 140 L140 156 M160 132 L172 146"
        fill="none"
        stroke="#2D2A26"
        strokeWidth="4"
        strokeLinecap="round"
      />
      <circle cx="78" cy="94" r="25" fill="#2D2A26" />
      <circle cx="70" cy="86" r="5" fill="#FFFCF4" />
      <circle cx="69" cy="86" r="2" fill="#2D2A26" />
      <path
        d="M68 103 Q78 112 88 103"
        fill="none"
        stroke="#F2C14E"
        strokeWidth="3"
        strokeLinecap="round"
      />
      <path
        d="M68 72 Q58 50 48 56"
        fill="none"
        stroke="#2D2A26"
        strokeWidth="3"
        strokeLinecap="round"
      />
      <circle cx="46" cy="56" r="4" fill="#2D2A26" />
    </svg>
  );
}

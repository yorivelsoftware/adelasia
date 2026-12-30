import { UserRound } from "lucide-react";

export function PersonAvatar({ portrait }: { portrait?: string | null }) {
  return (
    <span className="person-avatar" aria-hidden="true">
      {portrait ? (
        <img src={portrait} alt="" draggable={false} />
      ) : (
        <UserRound strokeWidth={1.4} />
      )}
    </span>
  );
}

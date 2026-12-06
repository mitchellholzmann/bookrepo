import { Link } from '@inertiajs/react';

export interface Neighbour {
    id: number;
    title: string;
}

interface Props {
    story: string;
    previous: Neighbour | null;
    next: Neighbour | null;
}

export default function ChapterNav({ story, previous, next }: Props) {
    return (
        <nav aria-label="Chapters" className="flex justify-between gap-6 border-t border-zinc-200 pt-6 text-sm">
            {previous ? <NeighbourLink story={story} chapter={previous} label="Previous" /> : <span />}
            {next && <NeighbourLink story={story} chapter={next} label="Next" align="end" />}
        </nav>
    );
}

interface NeighbourLinkProps {
    story: string;
    chapter: Neighbour;
    label: string;
    align?: 'start' | 'end';
}

function NeighbourLink({ story, chapter, label, align = 'start' }: NeighbourLinkProps) {
    return (
        <Link
            href={`/stories/${story}/chapters/${chapter.id}`}
            className={`group flex max-w-[45%] flex-col gap-0.5 ${align === 'end' ? 'items-end text-right' : 'items-start'}`}
        >
            <span className="text-zinc-600">{label}</span>
            <span className="font-medium underline-offset-4 group-hover:underline">{chapter.title}</span>
        </Link>
    );
}

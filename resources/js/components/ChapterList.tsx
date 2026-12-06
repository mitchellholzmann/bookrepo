import {
    Accessibility,
    type DragEndEvent,
    type DragOverEvent,
    type DragStartEvent,
    type Draggable,
} from '@dnd-kit/dom';
import { arrayMove, move } from '@dnd-kit/helpers';
import { DragDropProvider } from '@dnd-kit/react';
import { isSortable, useSortable } from '@dnd-kit/react/sortable';
import { Link, router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { publishStateLabel, type PublishState } from '../lib/publishState';
import type { ChapterAccess } from './ChapterAccessField';

interface Chapter {
    id: number;
    title: string;
    state: PublishState;
    published_at: string | null;
    access: ChapterAccess;
    minimum_tier: string | null;
}

interface Props {
    storyId: number;
    chapters: Chapter[];
}

type Direction = 'up' | 'down';

function place(source: Draggable | null, index?: number) {
    if (!isSortable(source)) {
        return undefined;
    }

    return `${source.data.title}, chapter ${(index ?? source.index) + 1} of ${source.data.count}`;
}

const spokenDragging = Accessibility.configure({
    screenReaderInstructions: {
        draggable:
            'To move this chapter, press space or enter. Use the up and down arrow keys to move it. Press space or enter again to put it down, or press escape to leave it where it was.',
    },
    announcements: {
        dragstart({ operation: { source } }: DragStartEvent) {
            const picked = place(source);

            return picked && `Picked up ${picked}.`;
        },
        // While a chapter is on its way, its own place is not updated yet. The place it moves over is.
        dragover({ operation: { source, target } }: DragOverEvent) {
            const moved = isSortable(target) && target.id !== source?.id ? place(source, target.index) : undefined;

            return moved && `Moved ${moved}.`;
        },
        dragend({ operation: { source }, canceled }: DragEndEvent) {
            if (!isSortable(source)) {
                return undefined;
            }

            return canceled ? `Not moved: ${place(source, source.initialIndex)}.` : `Put down ${place(source)}.`;
        },
    },
});

export default function ChapterList({ storyId, chapters }: Props) {
    const [unsaved, setUnsaved] = useState<Chapter[] | null>(null);
    const [message, setMessage] = useState('');
    const [error, setError] = useState('');
    const list = useRef<HTMLOListElement>(null);
    const refocus = useRef<{ id: number; direction: Direction } | null>(null);

    const shown = unsaved ?? chapters;
    const sortable = shown.length > 1;

    // A row that moves in the page, or a button that becomes disabled, loses the keyboard focus.
    useEffect(() => {
        const target = refocus.current;

        if (!target) {
            return;
        }

        refocus.current = null;

        const row = list.current?.querySelector(`[data-chapter="${target.id}"]`);
        const button =
            row?.querySelector<HTMLButtonElement>(`[data-move="${target.direction}"]:enabled`) ??
            row?.querySelector<HTMLButtonElement>('[data-move]:enabled');

        button?.focus();
    });

    function save(next: Chapter[], moved: Chapter) {
        setUnsaved(next);
        setMessage('');
        setError('');

        router.put(
            `/writing/stories/${storyId}/chapter-order`,
            { chapters: next.map((chapter) => chapter.id) },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () =>
                    setMessage(`Saved. ${moved.title} is now chapter ${next.indexOf(moved) + 1} of ${next.length}.`),
                onError: (errors) => setError(errors.chapters ?? 'The new order could not be saved.'),
                onFinish: () => setUnsaved((current) => (current === next ? null : current)),
            },
        );
    }

    function step(index: number, direction: Direction) {
        const chapter = shown[index];

        refocus.current = { id: chapter.id, direction };
        save(arrayMove(shown, index, direction === 'up' ? index - 1 : index + 1), chapter);
    }

    return (
        <DragDropProvider
            plugins={(defaults) => [...defaults, spokenDragging]}
            onDragEnd={(event) => {
                const next = move(shown, event);
                const moved = shown.find((chapter) => chapter.id === event.operation.source?.id);

                if (next !== shown && moved) {
                    save(next, moved);
                }
            }}
        >
            <ol ref={list} className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                {shown.map((chapter, index) => (
                    <Row
                        key={chapter.id}
                        storyId={storyId}
                        chapter={chapter}
                        index={index}
                        count={shown.length}
                        sortable={sortable}
                        onStep={(direction) => step(index, direction)}
                    />
                ))}
            </ol>
            {sortable && (
                <div className="min-h-5 text-sm">
                    <p role="status" className="text-zinc-600">
                        {message}
                    </p>
                    {error && (
                        <p role="alert" className="text-red-700">
                            {error}
                        </p>
                    )}
                </div>
            )}
        </DragDropProvider>
    );
}

interface RowProps {
    storyId: number;
    chapter: Chapter;
    index: number;
    count: number;
    sortable: boolean;
    onStep: (direction: Direction) => void;
}

function Row({ storyId, chapter, index, count, sortable, onStep }: RowProps) {
    const { ref, handleRef, isDragSource } = useSortable({
        id: chapter.id,
        index,
        disabled: !sortable,
        data: { title: chapter.title, count },
    });

    return (
        <li
            ref={ref}
            data-chapter={chapter.id}
            className={`flex items-center gap-3 bg-white px-4 py-3 first:rounded-t-lg last:rounded-b-lg ${
                isDragSource ? 'relative z-10 shadow-lg' : ''
            }`}
        >
            {sortable && (
                <button
                    ref={handleRef}
                    type="button"
                    className="-ml-1 cursor-grab touch-none rounded-sm p-1 text-zinc-400 outline-offset-2 hover:text-zinc-900 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    <svg viewBox="0 0 16 16" aria-hidden="true" className="size-4 fill-current">
                        <circle cx="5" cy="3" r="1.5" />
                        <circle cx="5" cy="8" r="1.5" />
                        <circle cx="5" cy="13" r="1.5" />
                        <circle cx="11" cy="3" r="1.5" />
                        <circle cx="11" cy="8" r="1.5" />
                        <circle cx="11" cy="13" r="1.5" />
                    </svg>
                    <span className="sr-only">Drag {chapter.title} to another place</span>
                </button>
            )}
            <span className="w-6 shrink-0 text-right text-sm text-zinc-500 tabular-nums">{index + 1}</span>
            <div className="flex min-w-0 flex-1 flex-col">
                <Link
                    href={`/writing/stories/${storyId}/chapters/${chapter.id}/edit`}
                    className="self-start font-medium underline-offset-4 hover:underline"
                >
                    {chapter.title}
                </Link>
                <span className="text-sm text-zinc-600">
                    {publishStateLabel(chapter.state, chapter.published_at)}
                    {chapter.access === 'open' && ', for everyone'}
                    {chapter.access === 'tier' && `, for the tier ${chapter.minimum_tier}`}
                </span>
            </div>
            {sortable && (
                <div className="flex shrink-0 gap-4">
                    <StepButton direction="up" title={chapter.title} disabled={index === 0} onStep={onStep} />
                    <StepButton direction="down" title={chapter.title} disabled={index === count - 1} onStep={onStep} />
                </div>
            )}
        </li>
    );
}

interface StepButtonProps {
    direction: Direction;
    title: string;
    disabled: boolean;
    onStep: (direction: Direction) => void;
}

function StepButton({ direction, title, disabled, onStep }: StepButtonProps) {
    return (
        <button
            type="button"
            data-move={direction}
            disabled={disabled}
            onClick={() => onStep(direction)}
            className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:cursor-default disabled:no-underline disabled:opacity-40"
        >
            Move {direction}
            <span className="sr-only">: {title}</span>
        </button>
    );
}

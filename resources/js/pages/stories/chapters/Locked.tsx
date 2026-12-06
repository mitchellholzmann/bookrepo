import { Link, usePage } from '@inertiajs/react';

import ChapterNav, { type Neighbour } from '../../../components/ChapterNav';
import AppLayout from '../../../layouts/AppLayout';
import { lockSentence, type Lock } from '../../../lib/locks';

interface Props {
    story: {
        title: string;
        slug: string;
    };
    chapter: {
        number: number;
        title: string;
        preview: string;
    };
    lock: Lock;
    open_to: string | null;
    previous: Neighbour | null;
    next: Neighbour | null;
}

export default function Locked({ story, chapter, lock, open_to: openTo, previous, next }: Props) {
    const { auth } = usePage().props;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <article className="flex flex-col gap-8">
                <header className="flex flex-col gap-1">
                    <p className="text-sm text-zinc-600">Chapter {chapter.number}</p>
                    <h1 className="text-3xl font-semibold tracking-tight">{chapter.title}</h1>
                </header>
                {chapter.preview && (
                    // The first words of the chapter, with the formatting taken out on the server.
                    <p
                        className="mask-b-from-20% text-lg leading-relaxed"
                        dangerouslySetInnerHTML={{ __html: chapter.preview }}
                    />
                )}
                <section
                    aria-labelledby="locked-heading"
                    className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-6"
                >
                    <h2 id="locked-heading" className="text-lg font-semibold tracking-tight">
                        {'tier' in lock ? 'This chapter is for supporters' : 'This chapter is not open to you yet'}
                    </h2>
                    <p className="text-zinc-700">{lockSentence(lock)}</p>
                    {openTo && !('tier' in lock) && (
                        <p className="text-zinc-700">Readers with the tier {openTo} can read it now.</p>
                    )}
                    {!auth.user && (
                        <p className="text-zinc-700">
                            Do you have a tier?{' '}
                            <Link href="/login" className="font-medium text-zinc-900 underline underline-offset-4">
                                Log in
                            </Link>{' '}
                            to read on.
                        </p>
                    )}
                </section>
            </article>
            <ChapterNav story={story.slug} previous={previous} next={next} />
        </AppLayout>
    );
}

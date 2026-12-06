import { Form, Link, usePage } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: {
        title: string;
        slug: string;
    };
    following: boolean;
}

export default function Show({ story, following }: Props) {
    // The address of this page carries the signature of the link in the email, and stopping needs it too.
    const { url } = usePage();

    if (!following) {
        return (
            <AppLayout>
                <h1 className="text-3xl font-semibold tracking-tight">You do not follow {story.title}</h1>
                <p className="text-zinc-600">You get no emails about new chapters of this story.</p>
                <p>
                    <Link href="/" className="text-sm font-medium underline underline-offset-4">
                        To the home page
                    </Link>
                </p>
            </AppLayout>
        );
    }

    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Stop following {story.title}?</h1>
            <p className="text-zinc-600">
                You will get no more emails about new chapters of this story. You can follow it again at any time.
            </p>
            <Form action={url} method="delete" className="flex items-center gap-4">
                {({ processing }) => (
                    <>
                        <button
                            type="submit"
                            disabled={processing}
                            className="cursor-pointer rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                        >
                            Stop following
                        </button>
                        <Link
                            href={`/stories/${story.slug}`}
                            className="text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                        >
                            Keep following
                        </Link>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}

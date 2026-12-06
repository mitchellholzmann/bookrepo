import { Form, Link } from '@inertiajs/react';

interface Props {
    story: string;
    /** Whether the reader follows the story, or null when nobody is logged in. */
    following: boolean | null;
}

export default function FollowButton({ story, following }: Props) {
    if (following === null) {
        return (
            <Link href="/login" className="text-sm font-medium underline underline-offset-4">
                Log in to follow
            </Link>
        );
    }

    return (
        <Form
            action={`/stories/${story}/follow`}
            method={following ? 'delete' : 'post'}
            options={{ preserveScroll: true }}
        >
            {({ processing }) => (
                <button
                    type="submit"
                    disabled={processing}
                    className="cursor-pointer rounded-md border border-zinc-300 bg-white px-4 py-2 text-sm font-medium outline-offset-2 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:opacity-60"
                >
                    {following ? 'Stop following' : 'Follow'}
                </button>
            )}
        </Form>
    );
}

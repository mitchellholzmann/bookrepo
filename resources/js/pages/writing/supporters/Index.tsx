import { Form, Link } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';
import { formatDate } from '../../../lib/dates';

interface Supporter {
    id: number;
    name: string;
    email: string;
    tier: string;
    ends_at: string | null;
    ended: boolean;
    /** The reader pays for the tier with a membership. */
    paid: boolean;
}

function period(supporter: Supporter) {
    if (!supporter.ends_at) {
        return 'without an end date';
    }

    if (supporter.paid) {
        return supporter.ended ? `membership ended on ${formatDate(supporter.ends_at)}` : 'paying member';
    }

    return `${supporter.ended ? 'ended on' : 'until'} ${formatDate(supporter.ends_at)}`;
}

export default function Index({ supporters }: { supporters: Supporter[] }) {
    return (
        <AppLayout>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Supporters</h1>
                <Link
                    href="/writing/supporters/create"
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    Give a tier
                </Link>
            </div>
            <p className="max-w-xl text-zinc-600">
                The readers who have a tier, because they pay for it or because you gave it to them. To change the tier
                or the end date of a reader you gave a tier to, give them a tier again.
            </p>
            {supporters.length === 0 ? (
                <p className="text-zinc-600">No reader has a tier yet.</p>
            ) : (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {supporters.map((supporter) => (
                        <li key={supporter.id} className="flex items-center justify-between gap-4 px-4 py-3">
                            <div className="flex min-w-0 flex-col">
                                <span className="font-medium">{supporter.name}</span>
                                <span className="text-sm break-words text-zinc-600">{supporter.email}</span>
                                <span className="text-sm text-zinc-600">
                                    {supporter.tier}, {period(supporter)}
                                </span>
                            </div>
                            {!supporter.paid && (
                                <Form
                                    action={`/writing/supporters/${supporter.id}`}
                                    method="delete"
                                    options={{ preserveScroll: true }}
                                    className="shrink-0"
                                >
                                    {({ processing }) => (
                                        <button
                                            type="submit"
                                            disabled={processing}
                                            className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60"
                                        >
                                            Take away
                                            <span className="sr-only">: the tier of {supporter.name}</span>
                                        </button>
                                    )}
                                </Form>
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}

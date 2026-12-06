import { Form } from '@inertiajs/react';
import { useState } from 'react';

interface Props {
    action: string;
    heading: string;
    warning: string;
    label: string;
}

export default function DeleteSection({ action, heading, warning, label }: Props) {
    const [confirming, setConfirming] = useState(false);

    return (
        <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
            <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                {heading}
            </h2>
            <p className="text-sm text-zinc-600">{warning}</p>
            {confirming ? (
                <Form action={action} method="delete" className="flex items-center gap-4">
                    {({ processing }) => (
                        <>
                            <button
                                type="submit"
                                disabled={processing}
                                className="cursor-pointer rounded-md bg-red-700 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-red-800 focus-visible:outline-2 focus-visible:outline-red-700 disabled:opacity-60"
                            >
                                Yes, delete it
                            </button>
                            <button
                                type="button"
                                onClick={() => setConfirming(false)}
                                className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                            >
                                Keep it
                            </button>
                        </>
                    )}
                </Form>
            ) : (
                <button
                    type="button"
                    onClick={() => setConfirming(true)}
                    className="cursor-pointer self-start rounded-md border border-red-700 px-4 py-2 text-sm font-medium text-red-700 outline-offset-2 hover:bg-red-50 focus-visible:outline-2 focus-visible:outline-red-700"
                >
                    {label}
                </button>
            )}
        </section>
    );
}

import type { ReactNode } from 'react';

export default function SubmitButton({ processing, children }: { processing: boolean; children: ReactNode }) {
    return (
        <button
            type="submit"
            disabled={processing}
            className="self-start rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:opacity-60"
        >
            {children}
        </button>
    );
}

import type { SelectHTMLAttributes } from 'react';

interface Props extends SelectHTMLAttributes<HTMLSelectElement> {
    label: string;
    name: string;
    /** Pairs of a value and its text keep their order, also when the values are numbers. */
    options: Record<string, string> | [string, string][];
    error?: string;
}

export default function SelectField({ label, name, options, error, ...select }: Props) {
    const errorId = `${name}-error`;

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={name} className="text-sm font-medium">
                {label}
            </label>
            <select
                id={name}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId : undefined}
                className="self-start rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                {...select}
            >
                {(Array.isArray(options) ? options : Object.entries(options)).map(([value, text]) => (
                    <option key={value} value={value}>
                        {text}
                    </option>
                ))}
            </select>
            {error && (
                <p id={errorId} className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </div>
    );
}

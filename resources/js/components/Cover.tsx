interface Props {
    url: string | null;
    className?: string;
}

export default function Cover({ url, className = 'w-32' }: Props) {
    if (url) {
        return <img src={url} alt="" className={`${className} aspect-2/3 shrink-0 rounded-md object-cover`} />;
    }

    return (
        <span
            aria-hidden="true"
            className={`${className} flex aspect-2/3 shrink-0 items-center justify-center rounded-md border border-dashed border-zinc-300 bg-zinc-100 text-xs text-zinc-500`}
        >
            No cover
        </span>
    );
}

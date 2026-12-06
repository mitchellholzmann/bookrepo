import SelectField from './SelectField';

export interface TierOption {
    id: number;
    name: string;
}

interface Props {
    minimumTierId?: number | null;
    tiers: TierOption[];
    error?: string;
}

/** The choice to keep a post for readers with a tier. A writer without tiers has nothing to choose. */
export default function PostReadersField({ minimumTierId = null, tiers, error }: Props) {
    if (tiers.length === 0) {
        return null;
    }

    return (
        <SelectField
            label="Who can read it"
            name="minimum_tier_id"
            defaultValue={minimumTierId ?? ''}
            options={[
                ['', 'Everyone'],
                ...tiers.map((tier): [string, string] => [String(tier.id), `Only readers with the tier ${tier.name}`]),
            ]}
            error={error}
        />
    );
}

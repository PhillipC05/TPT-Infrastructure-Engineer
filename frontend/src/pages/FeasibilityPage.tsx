import { useNavigate } from 'react-router-dom';
import { Card, CardContent, CardHeader, CardTitle } from '../components/ui/Card';
import { Button } from '../components/ui/Button';

// The factors a site feasibility review covers. Nothing on this page is scored: no feasibility
// engine is connected, and the scores this page used to show were placeholders.
const FACTORS: { name: string; covers: string }[] = [
  { name: 'Geotechnical suitability', covers: 'Founding conditions, bearing capacity, groundwater' },
  { name: 'Environmental impact', covers: 'Vegetation clearance, waterways, contamination' },
  { name: 'Hydrological risk', covers: 'Flood plain location, overland flow, stormwater discharge' },
  { name: 'Traffic access', covers: 'Access roads, widening, construction traffic' },
  { name: 'Utility availability', covers: 'Water, wastewater, power, telecoms within reach' },
  { name: 'Regulatory compliance', covers: 'Resource or planning consents, design standards' },
  { name: 'Land ownership', covers: 'Title, easements, access rights' },
];

export default function FeasibilityPage() {
  const navigate = useNavigate();

  return (
    <div className="space-y-6">
      <div className="flex justify-between items-center">
        <div>
          <h1 className="text-2xl font-bold text-gray-900">Feasibility Analysis</h1>
          <p className="text-gray-500 mt-1">Site assessment factors</p>
        </div>
        <Button variant="outline" onClick={() => navigate('/compliance')}>Open Compliance Checker</Button>
      </div>

      <div role="note" className="rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
        No feasibility engine is connected, so this page does not score a site. The scores that used to
        appear here were placeholders and have been removed. The factors below are the checklist a
        feasibility review covers.
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Assessment factors</CardTitle>
        </CardHeader>
        <CardContent className="divide-y divide-gray-100">
          {FACTORS.map((factor) => (
            <div key={factor.name} className="py-3">
              <p className="font-medium text-gray-900">{factor.name}</p>
              <p className="text-sm text-gray-500">{factor.covers}</p>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}

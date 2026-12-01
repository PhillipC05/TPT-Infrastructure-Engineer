import React, { useState } from 'react'
import { api } from '../lib/api'
import { apiDetail } from '../lib/apiError'
import type { ApiComplianceResult } from '../lib/apiTypes'
import { toast } from '../lib/toast'

// The rules run in the backend (`backend-rs/src/engines/compliance.rs`). This component only
// collects the inputs and shows what the server reports.

type Severity = 'pass' | 'warning' | 'fail'

// ── UI definitions ───────────────────────────────────────────────────────────

const TYPES = [
  { id: 'retaining_wall',   label: 'Retaining Wall',    std: 'AS 4678-2002' },
  { id: 'strip_foundation', label: 'Strip Foundation',  std: 'AS 2870-2011' },
  { id: 'box_culvert',      label: 'Box Culvert',       std: 'AS/NZS 1597'  },
  { id: 'stormwater_pipe',  label: 'Stormwater Pipe',   std: 'AS/NZS 3500.3' },
]

type ParamDef = { key: string; label: string; unit: string; def: number; step: number }
type BoolDef  = { key: string; label: string }

const NUM_PARAMS: Record<string, ParamDef[]> = {
  retaining_wall: [
    { key: 'height',            label: 'Wall height',        unit: 'm',   def: 2.0,  step: 0.1  },
    { key: 'embedment_depth',   label: 'Embedment depth',    unit: 'm',   def: 0.6,  step: 0.05 },
    { key: 'surcharge_kpa',     label: 'Surcharge',          unit: 'kPa', def: 5.0,  step: 0.5  },
    { key: 'overturning_ratio', label: 'Overturning ratio',  unit: '',    def: 1.5,  step: 0.05 },
    { key: 'sliding_ratio',     label: 'Sliding ratio',      unit: '',    def: 1.5,  step: 0.05 },
  ],
  strip_foundation: [
    { key: 'width',                label: 'Footing width',      unit: 'm',   def: 0.6,  step: 0.05 },
    { key: 'depth',                label: 'Footing depth',      unit: 'm',   def: 0.8,  step: 0.05 },
    { key: 'wall_thickness',       label: 'Wall thickness',     unit: 'm',   def: 0.2,  step: 0.05 },
    { key: 'bearing_capacity_kpa', label: 'Allowable bearing',  unit: 'kPa', def: 100,  step: 5    },
    { key: 'load_kn_per_m',        label: 'Applied load',       unit: 'kN/m', def: 100, step: 5   },
  ],
  box_culvert: [
    { key: 'span',           label: 'Span (internal)',    unit: 'm', def: 2.4,  step: 0.1  },
    { key: 'height',         label: 'Height (internal)',  unit: 'm', def: 1.8,  step: 0.1  },
    { key: 'cover',          label: 'Fill cover',         unit: 'm', def: 1.0,  step: 0.1  },
    { key: 'headroom_ratio', label: 'Headroom ratio',     unit: '',  def: 0.75, step: 0.05 },
  ],
  stormwater_pipe: [
    { key: 'diameter_mm',    label: 'Pipe diameter',      unit: 'mm', def: 300,  step: 50   },
    { key: 'slope_percent',  label: 'Slope',              unit: '%',  def: 1.0,  step: 0.1  },
    { key: 'depth_m',        label: 'Cover depth',        unit: 'm',  def: 0.6,  step: 0.05 },
  ],
}

const BOOL_PARAMS: Record<string, BoolDef[]> = {
  retaining_wall: [
    { key: 'drainage_layer',    label: 'Drainage layer present'         },
    { key: 'engineer_reviewed', label: 'CPEng sign-off obtained'        },
  ],
}

function SeverityBadge({ s }: { s: Severity }) {
  const cls = s === 'pass' ? 'bg-green-100 text-green-800'
    : s === 'warning' ? 'bg-amber-100 text-amber-800'
    : 'bg-red-100 text-red-800'
  return <span className={`text-xs font-semibold px-2 py-0.5 rounded-full uppercase ${cls}`}>{s}</span>
}

const ComplianceChecker: React.FC = () => {
  const [designType, setDesignType] = useState('retaining_wall')
  const [numParams, setNumParams]   = useState<Record<string, number>>({})
  const [boolVals,  setBoolVals]    = useState<Record<string, boolean>>({})
  const [report, setReport]         = useState<ApiComplianceResult | null>(null)
  const [checking, setChecking]     = useState(false)

  function selectType(id: string) {
    setDesignType(id)
    setNumParams({})
    setBoolVals({})
    setReport(null)
  }

  async function runCheck() {
    const numDefs  = NUM_PARAMS[designType]  ?? []
    const boolDefs = BOOL_PARAMS[designType] ?? []
    const params: Record<string, number | boolean> = {}
    numDefs.forEach(d  => { params[d.key]  = d.key in numParams ? numParams[d.key] : d.def })
    boolDefs.forEach(d => { params[d.key]  = d.key in boolVals  ? boolVals[d.key]  : true  })

    setChecking(true)
    try {
      setReport(await api.checkCompliance(designType, params))
    } catch (err) {
      setReport(null)
      toast.error(apiDetail(err, 'The compliance check failed.'))
    } finally {
      setChecking(false)
    }
  }

  const numDefs  = NUM_PARAMS[designType]  ?? []
  const boolDefs = BOOL_PARAMS[designType] ?? []

  const overallCls = !report ? ''
    : report.overall === 'pass'    ? 'text-green-700 bg-green-50 border-green-300'
    : report.overall === 'warning' ? 'text-amber-700 bg-amber-50 border-amber-300'
    :                                'text-red-700 bg-red-50 border-red-300'

  return (
    <div className="p-6 bg-gray-50 min-h-screen">
      <div className="max-w-7xl mx-auto">
        <h2 className="text-2xl font-bold text-gray-800 mb-1">Compliance Checker</h2>
        <p className="text-sm text-gray-500 mb-6">AS/NZS design validation, checked by the server. Not a structural design.</p>

        <div className="grid grid-cols-12 gap-6">
          {/* Left panel */}
          <div className="col-span-4">
            <div className="bg-white rounded-lg shadow p-5">
              <h3 className="font-semibold text-gray-700 mb-3">Design Type</h3>
              <div className="space-y-2 mb-5">
                {TYPES.map(t => (
                  <button key={t.id} onClick={() => selectType(t.id)}
                    className={`w-full text-left px-3 py-2.5 rounded-lg border text-sm transition-colors ${
                      designType === t.id
                        ? 'border-blue-500 bg-blue-50 text-blue-700'
                        : 'border-gray-200 hover:bg-gray-50'
                    }`}
                  >
                    <div className="font-medium">{t.label}</div>
                    <div className="text-xs text-gray-400">{t.std}</div>
                  </button>
                ))}
              </div>

              <h3 className="font-semibold text-gray-700 mb-3">Parameters</h3>
              <div className="space-y-3">
                {numDefs.map(d => (
                  <div key={d.key}>
                    <label className="text-xs text-gray-500 block mb-0.5">
                      {d.label}{d.unit ? ` (${d.unit})` : ''}
                    </label>
                    <input
                      type="number" step={d.step}
                      value={d.key in numParams ? numParams[d.key] : d.def}
                      onChange={e => setNumParams(p => ({ ...p, [d.key]: parseFloat(e.target.value) || 0 }))}
                      className="w-full border border-gray-300 rounded px-2 py-1.5 text-sm"
                    />
                  </div>
                ))}
                {boolDefs.map(d => (
                  <label key={d.key} className="flex items-center gap-2 text-sm cursor-pointer select-none">
                    <input
                      type="checkbox"
                      checked={d.key in boolVals ? boolVals[d.key] : true}
                      onChange={e => setBoolVals(b => ({ ...b, [d.key]: e.target.checked }))}
                      className="w-4 h-4 rounded"
                    />
                    {d.label}
                  </label>
                ))}
              </div>

              <button onClick={runCheck} disabled={checking}
                className="mt-5 w-full bg-blue-600 hover:bg-blue-700 disabled:opacity-60 text-white font-medium py-2 rounded-lg"
              >
                {checking ? 'Checking…' : 'Run Compliance Check'}
              </button>
            </div>
          </div>

          {/* Right panel */}
          <div className="col-span-8">
            {report ? (
              <div className="space-y-3">
                <div className={`border rounded-xl p-5 ${overallCls}`}>
                  <div className="flex justify-between items-start">
                    <div>
                      <div className="font-bold text-lg">
                        {report.overall === 'pass'    ? 'Compliant'
                         : report.overall === 'warning' ? 'Compliant with Warnings'
                         : 'Non-Compliant'}
                      </div>
                      <div className="text-sm mt-0.5">
                        {TYPES.find(t => t.id === report.design_type)?.label}
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="text-4xl font-black">{report.compliance_score}%</div>
                      <div className="text-xs opacity-70">compliance score</div>
                    </div>
                  </div>
                  <div className="flex gap-6 mt-3 text-sm font-medium">
                    <span>✅ {report.passed} passed</span>
                    <span>⚠️ {report.warnings} warnings</span>
                    <span>❌ {report.failures} failed</span>
                  </div>
                </div>

                {report.results.map(r => (
                  <div key={r.code} className="bg-white rounded-lg border border-gray-200 p-4">
                    <div className="flex justify-between items-start mb-1">
                      <div className="flex items-center gap-2">
                        <span className="font-mono text-xs text-gray-400">{r.code}</span>
                        <span className="font-medium text-sm text-gray-800">{r.name}</span>
                      </div>
                      <SeverityBadge s={r.severity} />
                    </div>
                    <p className="text-sm text-gray-600">{r.message}</p>
                    <div className="text-xs text-gray-400 mt-1">{r.standard}</div>
                  </div>
                ))}
              </div>
            ) : (
              <div className="bg-white rounded-lg shadow p-12 text-center">
                <div className="text-5xl mb-4">📋</div>
                <div className="text-gray-500">Select a design type, enter parameters and run the check</div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  )
}

export default ComplianceChecker
